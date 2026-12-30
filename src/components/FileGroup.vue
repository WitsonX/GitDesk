<template>
  <div class="fgwrap">
    <div v-if="title" class="fgroup">
      <input :key="headChecked ? 'on' : 'off'" type="checkbox" :checked="headChecked" @click.stop.prevent="$emit('toggle-all')" />
      {{ title }} <span class="n">{{ files.length }}</span>
    </div>
    <div v-if="!files.length && emptyText" class="empty" style="padding:8px">{{ emptyText }}</div>
    <div v-else-if="view === 'tree'" class="flist tree">
      <template v-for="r in treeRows" :key="r.key">
        <div v-if="r.dir" class="fdirrow" :class="{ selected: cursor === dirKey(r.path) }" :style="{ paddingLeft: (4 + r.depth * 16) + 'px' }" @click="toggleDir(r.path)" @contextmenu.prevent.stop="$emit('menu-dir', r.path, $event)">
          <span class="tw"><svg class="chev" :class="{ open: !collapsed.has(r.path) }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg></span>
          <input :key="dirAllStaged(r.path) ? 'on' : 'off'" type="checkbox" :checked="dirAllStaged(r.path)" @click.stop.prevent="$emit('toggle-files', dirFiles(r.path))" />
          <svg class="fico" width="18" height="18" viewBox="0 0 24 24" fill="#93c8f7" stroke="#559ce0" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path v-if="collapsed.has(r.path)" d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" />
            <path v-else d="M6 14l1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />
          </svg>
          {{ r.name }}
        </div>
        <div v-else class="frow" :style="{ paddingLeft: (4 + r.depth * 16) + 'px' }" :class="{ selected: cursor ? cursor === keyOf(r.file) : selected.includes(keyOf(r.file)) }" :data-fkey="keyOf(r.file)" @click="$emit('select', r.file, $event)" @contextmenu.prevent.stop="$emit('menu', r.file, $event)">
          <span class="fgutter"></span>
          <input :key="r.file.staged ? 'on' : 'off'" type="checkbox" :checked="r.file.staged" @click.stop.prevent="$emit('toggle', r.file)" />
          <span class="st" :class="statusClass(r.file)">{{ statusLabel(r.file) }}</span>
          <span class="fname">{{ r.name }}</span>
        </div>
      </template>
    </div>
    <div v-else-if="view === 'multi'" class="flist multi" :style="{ '--name-grow': nameGrow, '--path-grow': '1' }">
      <div class="fl-head">
        <span class="hlead"></span>
        <span class="hname hsort" :class="{ active: sortBase === 'name' }" @click="$emit('sort-by', 'name')">文件名<span v-if="sortBase === 'name'" class="hsort-arrow">{{ sortDesc ? '▼' : '▲' }}</span><span class="hresize" :class="{ active: resizing }" title="拖动调整列宽" @mousedown.prevent.stop="startColDrag" @click.stop></span></span>
        <span class="hpath hsort" :class="{ active: sortBase === 'path' }" @click="$emit('sort-by', 'path')">路径<span v-if="sortBase === 'path'" class="hsort-arrow">{{ sortDesc ? '▼' : '▲' }}</span></span>
      </div>
      <div class="frow" v-for="f in files" :key="f.path" :class="{ selected: cursor ? cursor === keyOf(f) : selected.includes(keyOf(f)) }" :data-fkey="keyOf(f)" @click="$emit('select', f, $event)" @contextmenu.prevent.stop="$emit('menu', f, $event)">
        <input :key="f.staged ? 'on' : 'off'" type="checkbox" :checked="f.staged" @click.stop.prevent="$emit('toggle', f)" />
        <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
        <span class="fname">{{ splitPath(f.path).name }}</span>
        <span class="fpath">{{ dirOf(f.path) }}</span>
      </div>
    </div>
    <div v-else class="flist">
      <div class="frow" v-for="f in files" :key="f.path" :class="{ selected: cursor ? cursor === keyOf(f) : selected.includes(keyOf(f)) }" :data-fkey="keyOf(f)" @click="$emit('select', f, $event)" @contextmenu.prevent.stop="$emit('menu', f, $event)">
        <input :key="f.staged ? 'on' : 'off'" type="checkbox" :checked="f.staged" @click.stop.prevent="$emit('toggle', f)" />
        <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
        <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
      </div>
    </div>
  </div>
</template>

<script>
import { statusLabel, statusClass, splitPath } from "../gitutil.js";
import { buildTreeRows, dirOf } from "../filelist.js";

export default {
  name: "FileGroup",
  props: {
    title: { type: String, default: "" },
    files: { type: Array, default: () => [] },
    view: { type: String, default: "single" },
    mode: { type: String, default: "mixed" },
    emptyText: { type: String, default: "" },
    selected: { type: Array, default: () => [] },
    cursor: { type: String, default: "" },
    sort: { type: String, default: "path" },
    nameRatio: { type: Number, default: 0.565 },
  },
  emits: ["select", "toggle", "toggle-all", "toggle-files", "menu", "menu-dir", "sort-by", "col-ratio", "col-ratio-end"],
  data() {
    return { collapsed: new Set(), resizing: false };
  },
  computed: {
    headChecked() { return this.files.length > 0 && this.files.every((f) => f.staged); },
    treeRows() { return buildTreeRows(this.files, this.collapsed); },
    nameGrow() { return (this.nameRatio / (1 - this.nameRatio)).toFixed(4); },
    sortBase() { return this.sort.startsWith("name") ? "name" : this.sort.startsWith("path") ? "path" : ""; },
    sortDesc() { return this.sort.endsWith("-desc"); },
  },
  methods: {
    statusLabel, statusClass, splitPath, dirOf,
    keyOf(f) {
      if (this.mode === "staged") return "s:" + f.path;
      if (this.mode === "unstaged") return "w:" + f.path;
      return (f.staged && !f.hasWork ? "s:" : "w:") + f.path;
    },
    toggleDir(path) {
      const next = new Set(this.collapsed);
      if (next.has(path)) next.delete(path); else next.add(path);
      this.collapsed = next;
    },
    startColDrag(e) {
      const head = e.currentTarget.closest(".fl-head");
      if (!head) return;
      const hn = head.querySelector(".hname");
      const hp = head.querySelector(".hpath");
      if (!hn || !hp) return;
      const nameW = hn.getBoundingClientRect().width;
      const total = nameW + hp.getBoundingClientRect().width;
      if (!total) return;
      const startX = e.clientX;
      const startRatio = nameW / total;
      this.resizing = true;
      const move = (ev) => {
        const ratio = Math.max(0.15, Math.min(0.85, startRatio + (ev.clientX - startX) / total));
        this.$emit("col-ratio", ratio);
      };
      const up = () => {
        this.resizing = false;
        window.removeEventListener("mousemove", move);
        window.removeEventListener("mouseup", up);
        this.$emit("col-ratio-end");
      };
      window.addEventListener("mousemove", move);
      window.addEventListener("mouseup", up);
    },
    dirFiles(path) {
      const prefix = path + "/";
      return this.files.filter((f) => f.path.startsWith(prefix));
    },
    dirAllStaged(path) {
      const list = this.dirFiles(path);
      return list.length > 0 && list.every((f) => f.staged);
    },
    dirKey(path) { return this.mode + ":d:" + path; },
    allDirs() {
      const set = new Set();
      for (const f of this.files) {
        const parts = f.path.split("/");
        for (let i = 1; i < parts.length; i++) set.add(parts.slice(0, i).join("/"));
      }
      return set;
    },
    expandAll() { this.collapsed = new Set(); },
    collapseAll() { this.collapsed = this.allDirs(); },
    isDirCollapsed(path) { return this.collapsed.has(path); },
    setDirOpen(path, open) {
      if (this.collapsed.has(path) === !open) return;
      const next = new Set(this.collapsed);
      if (open) next.delete(path); else next.add(path);
      this.collapsed = next;
    },
    visibleRows() {
      if (this.view === "tree") {
        return this.treeRows.map((r) => {
          if (r.dir) return { kind: "dir", key: this.dirKey(r.path), path: r.path, depth: r.depth };
          return { kind: "file", key: this.keyOf(r.file), file: r.file, depth: r.depth, parent: dirOf(r.file.path) || null };
        });
      }
      return this.files.map((f) => ({ kind: "file", key: this.keyOf(f), file: f }));
    },
  },
};
</script>
