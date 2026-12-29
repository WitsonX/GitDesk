const STORAGE_KEY = "gitdesk.excludeRules";

export function loadExcludeText() {
  try { return localStorage.getItem(STORAGE_KEY) || ""; } catch { return ""; }
}

export function saveExcludeText(text) {
  try { localStorage.setItem(STORAGE_KEY, text || ""); } catch { /* 忽略隐私模式写入失败 */ }
}

export function parseExcludeRules(text) {
  return String(text || "")
    .split(/\r?\n/)
    .map((s) => s.trim().replace(/\\/g, "/"))
    .filter(Boolean);
}

function escapeRegExp(ch) {
  return /[.+^${}()|[\]\\]/.test(ch) ? "\\" + ch : ch;
}

// 通配编译：* 跨目录匹配任意字符，? 匹配单个非斜杠字符
function wildcardBody(pattern) {
  let out = "";
  for (const ch of pattern) {
    if (ch === "*") out += ".*";
    else if (ch === "?") out += "[^/]";
    else out += escapeRegExp(ch);
  }
  return out;
}

export function buildRuleMatcher(rule) {
  const r = rule.replace(/\\/g, "/");
  const lower = r.toLowerCase();
  if (r.includes("*") || r.includes("?")) {
    // 末尾 / 表示匹配该目录下的所有文件
    const dirOnly = /\/+$/.test(r);
    const trimmed = dirOnly ? r.replace(/\/+$/, "") : r;
    const body = wildcardBody(trimmed);
    // 不含 / 的通配规则匹配文件名（或目录名），可作用于任意层级；含 / 则按全路径匹配
    const re = trimmed.includes("/")
      ? new RegExp(dirOnly ? `^${body}/.*$` : `^${body}$`, "i")
      : new RegExp(dirOnly ? `(^|/)${body}/` : `(^|/)${body}$`, "i");
    return (path) => re.test(path);
  }
  if (lower.startsWith("/")) {
    const prefix = lower.replace(/^\/+/, "");
    return (path) => path.toLowerCase().startsWith(prefix);
  }
  return (path) => path.toLowerCase().includes(lower);
}

export function createExcludeMatcher(rules) {
  const list = Array.isArray(rules) ? rules : parseExcludeRules(rules);
  if (!list.length) return () => false;
  const matchers = list.map(buildRuleMatcher);
  return (filePath) => {
    const path = String(filePath || "").replace(/\\/g, "/");
    return matchers.some((m) => m(path));
  };
}
