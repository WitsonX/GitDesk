export function relativeDate(raw) {
  const ts = Number(raw);
  if (!Number.isFinite(ts) || ts <= 0) return raw || "";
  const d = new Date(ts * 1000);
  const now = new Date();
  const dayStart = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const dayDiff = Math.round((dayStart(now) - dayStart(d)) / 86400000);
  const hm = (x) => String(x.getHours()).padStart(2, "0") + ":" + String(x.getMinutes()).padStart(2, "0");
  if (dayDiff === 0) return "今天 " + hm(d);
  if (dayDiff === 1) return "昨天 " + hm(d);
  if (dayDiff === 2) return "前天 " + hm(d);
  return formatDateTime(raw);
}

export function formatDateTime(raw) {
  const ts = Number(raw);
  if (!Number.isFinite(ts) || ts <= 0) return raw || "";
  const d = new Date(ts * 1000);
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

export function splitStatus(entries) {
  const staged = [];
  const unstaged = [];
  const untracked = [];
  for (const e of entries) {
    if (e.x === "?" && e.y === "?") {
      untracked.push(e);
      continue;
    }
    if (e.x !== " " && e.x !== "?") staged.push(e);
    if (e.y !== " " && e.y !== "?") unstaged.push(e);
  }
  return { staged, unstaged, untracked };
}

export function statusLabel(e) {
  const c = e.x !== " " && e.x !== "?" ? e.x : e.y;
  return { M: "M", A: "A", D: "D", R: "R", C: "C", U: "U", "?": "?" }[c] || c;
}

export function statusClass(e) {
  const l = statusLabel(e);
  if (l === "A") return "a";
  if (l === "D") return "d";
  if (l === "?") return "u";
  return "m";
}

export function splitPath(path) {
  const i = path.lastIndexOf("/");
  return i === -1 ? { dir: "", name: path } : { dir: path.slice(0, i + 1), name: path.slice(i + 1) };
}

export function parseDiff(text) {
  const lines = [];
  let oldLine = 0;
  let newLine = 0;
  for (const raw of text.split("\n")) {
    if (!raw) continue;
    if (raw.startsWith("diff --git") || raw.startsWith("index ") || raw.startsWith("--- ") || raw.startsWith("+++ ") || raw.startsWith("new file") || raw.startsWith("deleted file") || raw.startsWith("similarity") || raw.startsWith("rename ")) {
      continue;
    }
    if (raw.startsWith("@@")) {
      const m = raw.match(/@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/);
      if (m) { oldLine = +m[1]; newLine = +m[2]; }
      lines.push({ type: "hunk", ln: "", code: raw });
      continue;
    }
    if (raw.startsWith("+")) {
      lines.push({ type: "add", ln: newLine++, code: raw });
    } else if (raw.startsWith("-")) {
      lines.push({ type: "del", ln: oldLine++, code: raw });
    } else if (raw.startsWith("\\")) {
      continue;
    } else {
      lines.push({ type: "ctx", ln: newLine, code: raw });
      oldLine++; newLine++;
    }
  }
  return lines;
}

export function diffStats(text) {
  let plus = 0, minus = 0;
  for (const raw of text.split("\n")) {
    if (raw.startsWith("+") && !raw.startsWith("+++")) plus++;
    else if (raw.startsWith("-") && !raw.startsWith("---")) minus++;
  }
  return { plus, minus };
}

export function refBadges(refs) {
  if (!refs) return [];
  const out = [];
  for (let part of refs.split(",")) {
    part = part.trim();
    if (!part) continue;
    if (part.startsWith("HEAD -> ")) {
      out.push({ type: "head", text: "HEAD" });
      out.push({ type: "branch", text: part.slice(8) });
    } else if (part === "HEAD") {
      out.push({ type: "head", text: "HEAD" });
    } else if (part.startsWith("tag: ")) {
      out.push({ type: "tag", text: part.slice(5) });
    } else if (part.includes("/")) {
      out.push({ type: "remote", text: part });
    } else {
      out.push({ type: "branch", text: part });
    }
  }
  return out;
}

const LANE_COLORS = ["#2563eb", "#dc2626", "#d97706", "#059669", "#7c3aed", "#0891b2", "#db2777", "#65a30d"];

export function laneColor(lane) {
  return LANE_COLORS[lane % LANE_COLORS.length];
}

export function layoutGraph(commits, curLineExists = false) {
  // 每个 active 槽位 = { hash, line } 或 null；line 为线的编号，决定颜色
  const active = [];
  if (curLineExists) active.push({ hash: null, line: -1 }); // 为当前分支(HEAD)线预留最左泳道
  const rowOf = {};
  const lineOf = {};
  let nextLine = 0;
  const snaps = [];
  const placed = commits.map((c, row) => {
    rowOf[c.hash] = row;
    let lane = active.findIndex((s) => s && s.hash === c.hash);
    let line;
    if (lane === -1) {
      line = nextLine++;
      if (c.curLine && active.length && active[0] && active[0].hash === null) {
        active[0] = { hash: c.hash, line };
        lane = 0;
      } else {
        lane = active.indexOf(null);
        if (lane === -1) { lane = active.length; active.push(null); }
        active[lane] = { hash: c.hash, line };
      }
    } else {
      line = active[lane].line;
    }
    for (let i = 0; i < active.length; i++) {
      if (i !== lane && active[i] && active[i].hash === c.hash) active[i] = null;
    }
    active[lane] = null;
    lineOf[c.hash] = line;
    const parents = c.parents || [];
    parents.forEach((p, idx) => {
      const existing = active.findIndex((s) => s && s.hash === p);
      if (existing !== -1) {
        // 第一父被预留在更右的泳道：挪回当前泳道，侧线在父提交行拐入主线收尾（Sourcetree 同款）
        if (idx === 0 && existing > lane) {
          active[existing] = null;
          active[lane] = { hash: p, line };
        }
        return;
      }
      if (idx === 0) {
        active[lane] = { hash: p, line };
        return;
      }
      // 侧线（第二父起）插到主线紧邻右侧，弯线短而干净（Sourcetree 同款）
      const newLine = nextLine++;
      active.splice(lane + 1, 0, { hash: p, line: newLine });
    });
    // 回收空槽，宽度=活跃线数，避免泳道无限右移
    for (let i = active.length - 1; i >= 0; i--) if (active[i] === null) active.splice(i, 1);
    snaps.push(active.map((s) => (s ? s.hash : null)));
    return { ...c, lane, row, line, color: LANE_COLORS[line % LANE_COLORS.length] };
  });

  // 父提交尚未加载：沿预留泳道把线画到列表底，加载后自动接上（Sourcetree 同款）
  const pending = {};
  active.forEach((s, i) => { if (s && s.hash) pending[s.hash] = { lane: i, line: s.line }; });
  const edges = [];
  let maxLane = 0;
  const push = (e) => {
    maxLane = Math.max(maxLane, e.fromLane, e.toLane, e.passLane);
    edges.push(e);
  };
  for (const c of placed) {
    maxLane = Math.max(maxLane, c.lane);
    for (let pi = 0; pi < c.parents.length; pi++) {
      const p = c.parents[pi];
      const loaded = rowOf[p] !== undefined;
      const endRow = loaded ? rowOf[p] : commits.length;
      const line = loaded ? (pi === 0 ? c.line : lineOf[p]) : (pending[p] ? pending[p].line : c.line);
      const color = LANE_COLORS[line % LANE_COLORS.length];
      // 竖直段跟随预留槽位的实际泳道（空槽回收/侧线插入会移动槽位），移位处分段拐弯
      let segStart = c.row;
      let fromLane = c.lane;
      let pass = snaps[c.row].indexOf(p);
      if (pass === -1) pass = c.lane;
      for (let r = c.row + 1; r < endRow; r++) {
        const l = snaps[r].indexOf(p);
        if (l !== -1 && l !== pass) {
          push({ fromRow: segStart, fromLane, toRow: r, toLane: l, passLane: pass, color });
          segStart = r;
          fromLane = l;
          pass = l;
        }
      }
      const toLane = loaded ? placed[endRow].lane : snaps[commits.length - 1].indexOf(p);
      push({ fromRow: segStart, fromLane, toRow: endRow, toLane, passLane: pass, color });
    }
  }
  return { commits: placed, edges, maxLane };
}