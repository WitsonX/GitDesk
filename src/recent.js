const KEY = "gitdesk.recent";

export function recentRepos() {
  try {
    const list = JSON.parse(localStorage.getItem(KEY)) || [];
    // 过滤掉历史遗留 / 损坏的条目（缺少 path 或 path 非字符串），避免渲染时 normPath(undefined) 崩溃
    return Array.isArray(list) ? list.filter((r) => r && typeof r.path === "string" && r.path) : [];
  } catch { return []; }
}

export function rememberRepo(summary) {
  if (!summary || typeof summary.path !== "string" || !summary.path) return;
  const list = recentRepos();
  const idx = list.findIndex((r) => r.path === summary.path);
  if (idx >= 0) {
    list[idx] = { ...list[idx], name: summary.name, branch: summary.branch };
  } else {
    list.push({ path: summary.path, name: summary.name, branch: summary.branch });
  }
  localStorage.setItem(KEY, JSON.stringify(list));
}

export function removeRecent(path) {
  const list = recentRepos().filter((r) => r.path !== path);
  localStorage.setItem(KEY, JSON.stringify(list));
}