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

const LANE_COLORS = ["#2563eb", "#059669", "#d97706", "#7c3aed", "#dc2626", "#0891b2", "#db2777", "#65a30d"];

export function laneColor(lane) {
  return LANE_COLORS[lane % LANE_COLORS.length];
}

export function layoutGraph(commits) {
  const active = [];
  const rowOf = {};
  const placed = commits.map((c, row) => {
    rowOf[c.hash] = row;
    let lane = active.indexOf(c.hash);
    if (lane === -1) {
      lane = active.indexOf(null);
      if (lane === -1) { lane = active.length; active.push(null); }
    }
    for (let i = 0; i < active.length; i++) {
      if (i !== lane && active[i] === c.hash) active[i] = null;
    }
    active[lane] = null;
    const parents = c.parents || [];
    parents.forEach((p, idx) => {
      if (active.indexOf(p) !== -1) return;
      if (idx === 0) {
        active[lane] = p;
        return;
      }
      let pl = active.indexOf(null);
      if (pl === -1) { pl = active.length; active.push(null); }
      active[pl] = p;
    });
    return { ...c, lane, row };
  });

  const edges = [];
  let maxLane = 0;
  for (const c of placed) {
    maxLane = Math.max(maxLane, c.lane);
    for (const p of c.parents) {
      if (rowOf[p] === undefined) continue;
      const parent = placed[rowOf[p]];
      maxLane = Math.max(maxLane, parent.lane);
      edges.push({ fromRow: c.row, fromLane: c.lane, toRow: parent.row, toLane: parent.lane, color: laneColor(c.lane) });
    }
  }
  return { commits: placed, edges, maxLane };
}