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
    const x = normXY(e.x), y = normXY(e.y);
    if (x === "?" && y === "?") {
      untracked.push(e);
      continue;
    }
    if (x !== " ") staged.push(e);
    if (y !== " ") unstaged.push(e);
  }
  return { staged, unstaged, untracked };
}

// git status --porcelain=v2 用 "." 表示该侧无改动（如未暂存的修改是 ".M"），
// 而前端统一按空格 " " 判断，这里统一转换，避免把 "." 误当成已暂存。
export function normXY(c) { return !c || c === "." ? " " : c; }

export function normEntry(e) {
  if (!e) return e;
  const x = normXY(e.x), y = normXY(e.y);
  return x === e.x && y === e.y ? e : { ...e, x, y };
}

export function statusLabel(e) {
  const x = normXY(e.x), y = normXY(e.y);
  const c = x !== " " && x !== "?" ? x : y;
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
  // 每个 active 槽位 = { hash, line }；line 是线的唯一编号，决定颜色，并在各行快照里用来定位这条线的泳道
  const active = [];
  if (curLineExists) active.push({ hash: null, line: -1 }); // 为当前分支(HEAD)线预留最左泳道
  const rowOf = {};
  let nextLine = 0;
  const snaps = [];
  const placed = commits.map((c, row) => {
    rowOf[c.hash] = row;
    let lane = active.findIndex((s) => s && s.hash === c.hash);
    let line;
    // 最左泳道为当前分支(HEAD)线预留：即使 HEAD 提交此前已被其他分支（如领先的 origin/master）
    // 的第一父指针占位，也要把它拉回预留泳道，让那条侧线在 HEAD 处拐入、灰线接上 HEAD 点
    const reservedHead = active.length > 0 && active[0] && active[0].hash === null && active[0].line === -1;
    if (c.curLine && reservedHead) {
      line = nextLine++;
      active[0] = { hash: c.hash, line };
      lane = 0;
    } else if (lane === -1) {
      line = nextLine++;
      lane = active.indexOf(null);
      if (lane === -1) { lane = active.length; active.push(null); }
      active[lane] = { hash: c.hash, line };
    } else {
      line = active[lane].line;
    }
    // 多条线汇聚到同一提交：圆点落在最左的线，其余侧线在本行收尾
    for (let i = 0; i < active.length; i++) {
      if (i !== lane && active[i] && active[i].hash === c.hash) active[i] = null;
    }
    active[lane] = null;
    const parents = c.parents || [];
    const parentLines = [];
    parents.forEach((p, idx) => {
      if (idx === 0) {
        // 第一父沿当前线继续。若该父提交已被另一条线预留（分支在此汇入），两条线各自保留，
        // 侧线一直画到父提交所在行再拐入主线，而不是提前在主线上某条无关提交处并线。
        active[lane] = { hash: p, line };
        parentLines.push(line);
        return;
      }
      const existing = active.findIndex((s) => s && s.hash === p);
      if (existing !== -1) {
        parentLines.push(active[existing].line);
        return;
      }
      // 侧线（第二父起）插到主线紧邻右侧，弯线短而干净（Sourcetree 同款）
      const newLine = nextLine++;
      active.splice(lane + 1, 0, { hash: p, line: newLine });
      parentLines.push(newLine);
    });
    // 回收空槽，宽度=活跃线数，避免泳道无限右移
    for (let i = active.length - 1; i >= 0; i--) if (active[i] === null) active.splice(i, 1);
    snaps.push(active.map((s) => ({ hash: s.hash, line: s.line })));
    return { ...c, lane, row, line, color: LANE_COLORS[line % LANE_COLORS.length], parentLines };
  });

  // 按线定位：某一行上这条线（line）追踪的父提交（hash）位于哪条泳道
  const laneAt = (row, hash, line) => {
    const s = snaps[row];
    if (!s) return -1;
    return s.findIndex((x) => x && x.hash === hash && x.line === line);
  };

  // 父提交尚未加载：沿预留泳道把线画到列表底，加载后自动接上（Sourcetree 同款）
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
      const edgeLine = c.parentLines[pi];
      const color = LANE_COLORS[edgeLine % LANE_COLORS.length];
      // 竖直段跟随这条线在各行的实际泳道（空槽回收/侧线插入会移动槽位），移位处分段拐弯
      let segStart = c.row;
      let fromLane = c.lane;
      let pass = laneAt(c.row, p, edgeLine);
      if (pass === -1) pass = c.lane;
      for (let r = c.row + 1; r < endRow; r++) {
        const l = laneAt(r, p, edgeLine);
        if (l !== -1 && l !== pass) {
          push({ fromRow: segStart, fromLane, toRow: r, toLane: l, passLane: pass, color });
          segStart = r;
          fromLane = l;
          pass = l;
        }
      }
      let toLane;
      if (loaded) {
        toLane = placed[endRow].lane;
      } else {
        const l = laneAt(commits.length - 1, p, edgeLine);
        toLane = l !== -1 ? l : pass;
      }
      push({ fromRow: segStart, fromLane, toRow: endRow, toLane, passLane: pass, color });
    }
  }
  return { commits: placed, edges, maxLane };
}