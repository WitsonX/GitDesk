import hljs from "highlight.js/lib/common";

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
      lines.push({ type: "add", ln: newLine, oldLn: null, newLn: newLine, code: raw });
      newLine++;
    } else if (raw.startsWith("-")) {
      lines.push({ type: "del", ln: oldLine, oldLn: oldLine, newLn: null, code: raw });
      oldLine++;
    } else if (raw.startsWith("\\")) {
      continue;
    } else {
      lines.push({ type: "ctx", ln: newLine, oldLn: oldLine, newLn: newLine, code: raw });
      oldLine++; newLine++;
    }
  }
  return lines;
}

const EXT_LANG = {
  js: "javascript", mjs: "javascript", cjs: "javascript", jsx: "javascript",
  ts: "typescript", tsx: "typescript", mts: "typescript", cts: "typescript",
  json: "json", jsonc: "json", json5: "json",
  html: "xml", htm: "xml", xml: "xml", svg: "xml", xhtml: "xml",
  vue: "vue", svelte: "svelte",
  css: "css", scss: "scss", less: "less",
  md: "markdown", markdown: "markdown",
  py: "python", rs: "rust", go: "go", java: "java", kt: "kotlin", kts: "kotlin",
  c: "c", h: "c", cpp: "cpp", cc: "cpp", cxx: "cpp", hpp: "cpp", hh: "cpp",
  cs: "csharp", php: "php", rb: "ruby", swift: "swift", lua: "lua",
  sh: "bash", bash: "bash", zsh: "bash", yml: "yaml", yaml: "yaml", sql: "sql",
  toml: "ini", ini: "ini", conf: "ini",
};

function langForPath(path) {
  if (!path) return null;
  const base = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  if (base === "dockerfile") return hljs.getLanguage("dockerfile") ? "dockerfile" : null;
  if (base === "makefile" || base === "gnumakefile") return "makefile";
  const dot = base.lastIndexOf(".");
  if (dot < 0) return null;
  const lang = EXT_LANG[base.slice(dot + 1)];
  if (!lang || lang === "vue" || lang === "svelte") return lang || null;
  return hljs.getLanguage(lang) ? lang : null;
}

function escapeHtml(s) {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function hlLine(content, lang) {
  if (!content || !lang || content.length > 4000) return escapeHtml(content);
  if (!hljs.getLanguage(lang)) return escapeHtml(content);
  try {
    return hljs.highlight(content, { language: lang, ignoreIllegals: true }).value;
  } catch {
    return escapeHtml(content);
  }
}

function isHighSurrogate(c) { return c >= 0xd800 && c <= 0xdbff; }
function isLowSurrogate(c) { return c >= 0xdc00 && c <= 0xdfff; }

// 返回 [旧文本变化区间, 新文本变化区间]（相对传入内容的下标，半开区间）
function charDiffRanges(a, b) {
  if (a === b) return [[], []];
  const minLen = Math.min(a.length, b.length);
  let p = 0;
  while (p < minLen && a.charCodeAt(p) === b.charCodeAt(p)) p++;
  if (p > 0 && p < a.length && isLowSurrogate(a.charCodeAt(p)) && isHighSurrogate(a.charCodeAt(p - 1))) p--;
  let s = 0;
  while (s < minLen - p && a.charCodeAt(a.length - 1 - s) === b.charCodeAt(b.length - 1 - s)) s++;
  if (s > 0) {
    const la = a.length - s, lb = b.length - s;
    if (s < minLen && la > 0 && isLowSurrogate(a.charCodeAt(la)) && isHighSurrogate(a.charCodeAt(la - 1))) s--;
  }
  const aEnd = a.length - s, bEnd = b.length - s;
  const aMid = a.slice(p, aEnd), bMid = b.slice(p, bEnd);
  if (!aMid && !bMid) return [[], []];
  if (!aMid) return [[], [[p, bEnd]]];
  if (!bMid) return [[[p, aEnd]], []];
  const n = aMid.length, m = bMid.length;
  if (n * m > 120000) return [[[p, aEnd]], [[p, bEnd]]];
  const w = m + 1;
  const dp = new Int32Array((n + 1) * w);
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i * w + j] = aMid.charCodeAt(i) === bMid.charCodeAt(j)
        ? dp[(i + 1) * w + j + 1] + 1
        : Math.max(dp[(i + 1) * w + j], dp[i * w + j + 1]);
    }
  }
  const ma = [], mb = [];
  let i = 0, j = 0;
  while (i < n && j < m) {
    if (aMid.charCodeAt(i) === bMid.charCodeAt(j)) { ma.push(i); mb.push(j); i++; j++; }
    else if (dp[(i + 1) * w + j] >= dp[i * w + j + 1]) i++;
    else j++;
  }
  const gaps = (len, matches) => {
    const rs = [];
    let prev = 0;
    for (const k of matches) {
      if (k > prev) rs.push([p + prev, p + k]);
      prev = k + 1;
    }
    if (prev < len) rs.push([p + prev, p + len]);
    return rs;
  };
  return [gaps(n, ma), gaps(m, mb)];
}

function wrapRange(root, start, end) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes = [];
  let pos = 0;
  while (walker.nextNode()) {
    const n = walker.currentNode;
    nodes.push({ n, s: pos, e: pos + n.data.length });
    pos += n.data.length;
  }
  for (const { n, s } of nodes) {
    const ls = Math.max(0, start - s), le = Math.min(n.data.length, end - s);
    if (le <= ls) continue;
    const frag = document.createDocumentFragment();
    if (ls > 0) frag.appendChild(document.createTextNode(n.data.slice(0, ls)));
    const span = document.createElement("span");
    span.className = "hl";
    span.textContent = n.data.slice(ls, le);
    frag.appendChild(span);
    if (le < n.data.length) frag.appendChild(document.createTextNode(n.data.slice(le)));
    n.parentNode.replaceChild(frag, n);
  }
}

function applyRanges(html, ranges) {
  if (!ranges || !ranges.length) return html;
  const tpl = document.createElement("template");
  tpl.innerHTML = html;
  for (const [s, e] of ranges) wrapRange(tpl.content, s, e);
  const div = document.createElement("div");
  div.appendChild(tpl.content);
  return div.innerHTML;
}

const JS_LINE_RE = /^(import|export|const|let|var|function|async|await|class|return|if|for|while|switch|try|catch|throw|new|this|super|static|get|set)\b|^[}\])]|^\/\/|^\/\*|=>/;
const CSS_LINE_RE = /^[\w.#\-[\]>:\s,*]+\{\s*$|^[\w-]+\s*:\s*[^;]+;?\s*$/;

function sfcLineLang(state, content) {
  const t = content.trim();
  let m = /^<script\b([^>]*)>/i.exec(t);
  if (m) {
    const lm = /\blang\s*=\s*["']?([\w-]+)/i.exec(m[1]);
    const l = lm ? lm[1].toLowerCase() : "";
    state.block = "script";
    state.lang = l === "ts" || l === "tsx" ? "typescript" : l === "jsx" ? "javascript" : l ? l : "javascript";
    if (!hljs.getLanguage(state.lang)) state.lang = "javascript";
    return "xml";
  }
  if (/^<\/script\s*>/i.test(t)) { state.block = "xml"; state.lang = "xml"; return "xml"; }
  m = /^<style\b([^>]*)>/i.exec(t);
  if (m) {
    const lm = /\blang\s*=\s*["']?([\w-]+)/i.exec(m[1]);
    const l = lm ? lm[1].toLowerCase() : "";
    state.block = "style";
    state.lang = l === "scss" || l === "less" || l === "css" ? l : "css";
    return "xml";
  }
  if (/^<\/style\s*>/i.test(t)) { state.block = "xml"; state.lang = "xml"; return "xml"; }
  if (/^<template\b/i.test(t) || /^<\/template\s*>/i.test(t)) { state.block = "xml"; state.lang = "xml"; return "xml"; }
  if (state.block === "unknown") {
    if (JS_LINE_RE.test(t)) { state.block = "script"; state.lang = "javascript"; }
    else if (CSS_LINE_RE.test(t)) { state.block = "style"; state.lang = "css"; }
    else state.lang = "xml";
  }
  return state.lang;
}

export function renderDiff(text, path) {
  const lines = parseDiff(text);
  for (let i = 0; i < lines.length;) {
    if (lines[i].type !== "add" && lines[i].type !== "del") { i++; continue; }
    let j = i;
    while (j < lines.length && (lines[j].type === "add" || lines[j].type === "del")) j++;
    const dels = [], adds = [];
    for (let k = i; k < j; k++) (lines[k].type === "del" ? dels : adds).push(lines[k]);
    const n = Math.min(dels.length, adds.length);
    for (let k = 0; k < n; k++) {
      const [ra, rb] = charDiffRanges(dels[k].code.slice(1), adds[k].code.slice(1));
      if (ra.length) dels[k].ranges = ra.map(([s, e]) => [s + 1, e + 1]);
      if (rb.length) adds[k].ranges = rb.map(([s, e]) => [s + 1, e + 1]);
    }
    i = j;
  }
  const kind = langForPath(path);
  const sfc = kind === "vue" || kind === "svelte";
  const oldState = { block: "unknown", lang: "xml" };
  const newState = { block: "unknown", lang: "xml" };
  for (const l of lines) {
    if (l.type === "hunk") { l.html = escapeHtml(l.code); continue; }
    const prefix = l.code.slice(0, 1);
    const content = l.code.slice(1);
    let lang;
    if (sfc) {
      if (l.type === "del") lang = sfcLineLang(oldState, content);
      else if (l.type === "add") lang = sfcLineLang(newState, content);
      else { sfcLineLang(oldState, content); lang = sfcLineLang(newState, content); }
    } else {
      lang = kind;
    }
    const lit = hlLine(content, lang);
    const html = escapeHtml(prefix) + lit;
    l.html = l.ranges && l.ranges.length ? applyRanges(html, l.ranges) : html;
    const cr = l.ranges ? l.ranges.map(([s, e]) => [s - 1, e - 1]) : null;
    l.sideHtml = cr && cr.length ? applyRanges(lit, cr) : lit;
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