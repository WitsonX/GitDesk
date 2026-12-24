const KEY = "gitdesk.recent";

export function recentRepos() {
  try { return JSON.parse(localStorage.getItem(KEY)) || []; } catch { return []; }
}

export function rememberRepo(summary) {
  const list = recentRepos();
  const idx = list.findIndex((r) => r.path === summary.path);
  if (idx >= 0) {
    list[idx] = { ...list[idx], name: summary.name, branch: summary.branch };
  } else {
    list.push({ path: summary.path, name: summary.name, branch: summary.branch });
  }
  localStorage.setItem(KEY, JSON.stringify(list.slice(0, 8)));
}

export function removeRecent(path) {
  const list = recentRepos().filter((r) => r.path !== path);
  localStorage.setItem(KEY, JSON.stringify(list));
}