import { splitPath } from "./gitutil.js";

export const SORTS = [
  { key: "path", label: "路径按字母顺序" },
  { key: "path-desc", label: "路径按字母顺序（反向）" },
  { key: "name", label: "文件名按字母顺序" },
  { key: "name-desc", label: "文件名按字母顺序（反向）" },
  { key: "status", label: "文件状态" },
];

export const VIEWS = [
  { key: "single", label: "平面列表（单列）" },
  { key: "multi", label: "平面列表（多列）" },
  { key: "tree", label: "树状视图" },
];

const STATUS_RANK = { A: 0, C: 1, M: 2, R: 3, T: 4, U: 5, "?": 6, X: 7 };

export function dirOf(path) {
  const d = splitPath(path).dir;
  return d.endsWith("/") ? d.slice(0, -1) : d;
}

export function sortLabel(sort) {
  if (sort === "status") return "文件状态";
  const desc = sort.endsWith("-desc");
  const name = sort.startsWith("name") ? "文件名" : "路径";
  return name + (desc ? "反向" : "排序");
}

export function sortFiles(files, sort) {
  const list = [...files];
  const byPath = (a, b) => a.path.localeCompare(b.path, "zh");
  if (sort === "path") list.sort(byPath);
  else if (sort === "path-desc") list.sort((a, b) => byPath(b, a));
  else if (sort === "name" || sort === "name-desc") {
    const cmp = (a, b) => splitPath(a.path).name.localeCompare(splitPath(b.path).name, "zh") || byPath(a, b);
    list.sort(sort === "name" ? cmp : (a, b) => cmp(b, a));
  } else if (sort === "status") {
    list.sort((a, b) => (STATUS_RANK[a.x] ?? 99) - (STATUS_RANK[b.x] ?? 99) || byPath(a, b));
  }
  return list;
}

export function buildTreeRows(files, collapsed) {
  const root = { dirs: new Map(), files: [] };
  for (const f of files) {
    const parts = f.path.split("/");
    let node = root;
    for (let i = 0; i < parts.length - 1; i++) {
      const seg = parts[i];
      if (!node.dirs.has(seg)) node.dirs.set(seg, { dirs: new Map(), files: [] });
      node = node.dirs.get(seg);
    }
    node.files.push(f);
  }
  const rows = [];
  const walk = (node, depth, prefix) => {
    const dirs = [...node.dirs.keys()].sort((a, b) => a.localeCompare(b, "zh"));
    for (const d of dirs) {
      const path = prefix ? prefix + "/" + d : d;
      rows.push({ key: "d:" + path, dir: true, name: d, path, depth });
      if (!collapsed.has(path)) walk(node.dirs.get(d), depth + 1, path);
    }
    const files = [...node.files].sort((a, b) => splitPath(a.path).name.localeCompare(splitPath(b.path).name, "zh"));
    for (const f of files) {
      rows.push({ key: "f:" + f.path, dir: false, name: splitPath(f.path).name, file: f, depth });
    }
  };
  walk(root, 0, "");
  return rows;
}
