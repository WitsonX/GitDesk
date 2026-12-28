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
      folded: (Array.isArray(v?.folded) ? v.folded : []).map((t) => (/^[rgf]:/.test(t) ? t : "r:" + t)),
      foldOpen: false,
    };
  } catch {
    return { groups: [], membership: {}, order: {}, colors: {}, aliases: {}, folded: [], foldOpen: false };
  }
}

export function saveGroups(state) {
  localStorage.setItem(KEY, JSON.stringify({
    groups: state.groups,
    membership: state.membership,
    order: state.order || {},
    colors: state.colors || {},
    aliases: state.aliases || {},
    folded: state.folded || [],
    foldOpen: !!state.foldOpen,
  }));
}

export function newId() {
  return "g" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
}
