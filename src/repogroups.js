const KEY = "gitdesk.repoGroups";

export function loadGroups() {
  try {
    const v = JSON.parse(localStorage.getItem(KEY));
    return {
      groups: v?.groups || [],
      membership: v?.membership || {},
      order: v?.order || {},
      colors: v?.colors || {},
      aliases: v?.aliases || {},
    };
  } catch {
    return { groups: [], membership: {}, order: {}, colors: {}, aliases: {} };
  }
}

export function saveGroups(state) {
  localStorage.setItem(KEY, JSON.stringify({
    groups: state.groups,
    membership: state.membership,
    order: state.order || {},
    colors: state.colors || {},
    aliases: state.aliases || {},
  }));
}

export function newId() {
  return "g" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
}
