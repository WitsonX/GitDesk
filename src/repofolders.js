const KEY = "gitdesk.repoFolders";

export function loadFolders() {
  try {
    const v = JSON.parse(localStorage.getItem(KEY));
    return Array.isArray(v) ? v : [];
  } catch {
    return [];
  }
}

export function saveFolders(list) {
  localStorage.setItem(KEY, JSON.stringify(list));
}
