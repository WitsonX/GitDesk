<template>
  <div class="changes" tabindex="-1" @pointerdown="focusSelf">
    <div class="commit-info">
      <div class="ci-top">
        <span class="ci-hash" @click="copyHash" v-if="info">{{ info.short }}</span>
        <span class="ci-subject" :class="{ clamp: !subjectOpen && longSubject }">{{ info ? info.subject : "" }}</span>
      </div>
      <div class="ci-meta" v-if="info">
        {{ info.author }} · {{ formatDateTime(info.date) }}
        <span v-if="longSubject" class="ci-more" @click="subjectOpen = !subjectOpen">{{ subjectOpen ? "收起" : "展开全文" }}</span>
      </div>
    </div>
    <div class="filelists">
      <div class="fgroup">
        <template v-if="searchOpen">
          <span class="fl-search">
            <input class="fl-search-input" v-model="search" placeholder="搜索文件名 / 路径" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @keydown.esc.stop="onSearchEsc" />
            <span class="fl-search-n">{{ searchMatched }}</span>
            <span v-if="search" class="fl-search-x" @click.stop="search = ''">✕</span>
          </span>
        </template>
        <template v-else>本次提交改动 <span class="n">{{ store.commitFiles.length }}</span></template>
        <span class="fl-tools">
          <span class="fl-btn icon" :class="{ on: searchOpen || !!search }" title="搜索文件名 / 路径" @click="toggleSearch">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
          </span>
          <span class="fl-btn" @click="openMenu($event, 'sort')">{{ sortLabel }}
            <svg width="9" height="9" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true"><path d="M1 2.5h8L5 8.2z" /></svg>
          </span>
          <span class="fl-btn icon" @click="openMenu($event, 'view')">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
              <path d="M8 6h12M8 12h12M8 18h12M3.5 6h.01M3.5 12h.01M3.5 18h.01" />
            </svg>
          </span>
        </span>
      </div>

      <div v-if="view === 'tree'" class="flist tree">
        <template v-for="r in treeRows" :key="r.key">
          <div v-if="r.dir" class="fdirrow" :class="{ selected: cursor === 'd:' + r.path }" :style="{ paddingLeft: (4 + r.depth * 16) + 'px' }" @click="toggleDir(r.path)" @contextmenu.prevent.stop="dirMenu(r.path, $event)">
            <span class="tw"><svg class="chev" :class="{ open: !collapsed.has(r.path) }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg></span>
            <svg class="fico" width="18" height="18" viewBox="0 0 24 24" fill="#93c8f7" stroke="#559ce0" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path v-if="collapsed.has(r.path)" d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" />
              <path v-else d="M6 14l1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />
            </svg>
            {{ r.name }}
          </div>
          <div v-else class="frow" :style="{ paddingLeft: (4 + r.depth * 16 + 14) + 'px' }" :class="{ selected: cursor ? cursor === 'f:' + r.file.path : r.file.path === store.commitPath }" @click="clickFile(r.file.path)" @contextmenu.prevent.stop="fileMenu(r.file, $event)">
            <span class="st" :class="statusClass(r.file)">{{ statusLabel(r.file) }}</span>
            <span class="fname">{{ r.name }}</span>
          </div>
        </template>
      </div>
      <div v-else-if="view === 'multi'" class="flist multi">
        <div class="fl-head no-check"><span class="hlead"></span><span class="hname">文件名</span><span class="hpath">路径</span></div>
        <div class="frow" v-for="f in sortedFiles" :key="f.path" :class="{ selected: cursor ? cursor === 'f:' + f.path : f.path === store.commitPath }" @click="clickFile(f.path)" @contextmenu.prevent.stop="fileMenu(f, $event)">
          <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
          <span class="fname">{{ splitPath(f.path).name }}</span>
          <span class="fpath">{{ dirOf(f.path) }}</span>
        </div>
      </div>
      <div v-else class="flist">
        <div class="frow" v-for="f in sortedFiles" :key="f.path" :class="{ selected: cursor ? cursor === 'f:' + f.path : f.path === store.commitPath }" @click="clickFile(f.path)" @contextmenu.prevent.stop="fileMenu(f, $event)">
          <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
          <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
        </div>
      </div>
      <div class="empty" v-if="!store.commitFiles.length" style="padding:8px">该提交无文件改动</div>
      <div class="empty" v-else-if="!filteredFiles.length" style="padding:8px">没有匹配的文件</div>
    </div>

    <div v-if="menu" class="ctx-menu file-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <div class="ctx-head">{{ menu.kind === "sort" ? "排序方式" : "显示方式" }}</div>
      <div v-for="opt in menu.kind === 'sort' ? sortOptions : viewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
        <svg class="tick" :class="{ on: (menu.kind === 'sort' ? sort : view) === opt.key }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ opt.label }}
      </div>
    </div>

    <div v-if="rowMenu" class="ctx-menu file-menu row-menu" :style="{ left: rowMenu.x + 'px', top: rowMenu.y + 'px' }" @mousedown.stop>
      <template v-for="(it, i) in rowMenu.items" :key="i">
        <div v-if="it.sep" class="ctx-sep"></div>
        <div v-else class="ctx-item" :class="{ danger: it.danger, disabled: it.disabled }" @click="!it.disabled && it.act()">{{ it.label }}</div>
      </template>
    </div>
  </div>
</template>

<script>
import { store, selectCommitFile, selectedCommitInfo, openIn, showFileAtCommit, copyText } from "../store.js";
import { statusLabel, statusClass, splitPath, formatDateTime } from "../gitutil.js";
import { SORTS, VIEWS, sortLabel, sortFiles, buildTreeRows, dirOf } from "../filelist.js";

function readPref(key, def) {
  try { return localStorage.getItem(key) || def; } catch { return def; }
}

export default {
  name: "CommitChanges",
  inject: ["toast"],
  data() {
    return {
      store,
      sort: readPref("gitdesk.fileSort", "path"),
      view: readPref("gitdesk.fileView", "single"),
      collapsed: new Set(),
      search: "",
      searchOpen: false,
      cursor: "",
      menu: null,
      rowMenu: null,
      subjectOpen: false,
      sortOptions: SORTS,
      viewOptions: VIEWS,
    };
  },
  computed: {
    info() { return selectedCommitInfo(); },
    isMac() { return /Mac/i.test(navigator.userAgent); },
    finderLabel() { return /Windows/i.test(navigator.userAgent) ? "在资源管理器中显示" : "在访达中显示"; },
    longSubject() { return !!this.info && this.info.subject.length > 80; },
    sortLabel() { return sortLabel(this.sort); },
    searchKey() { return this.search.trim().toLowerCase(); },
    filteredFiles() {
      const q = this.searchKey;
      if (!q) return this.store.commitFiles;
      return this.store.commitFiles.filter((f) => f.path.toLowerCase().includes(q));
    },
    searchMatched() { return this.filteredFiles.length; },
    sortedFiles() { return sortFiles(this.filteredFiles, this.sort); },
    treeRows() { return buildTreeRows(this.filteredFiles, this.collapsed); },
  },
  watch: {
    "store.selectedCommit"() {
      this.subjectOpen = false;
      this.collapsed = new Set();
      this.cursor = "";
      this.rowMenu = null;
      this.search = "";
      this.searchOpen = false;
    },
    view() { this.cursor = ""; },
  },
  mounted() {
    window.addEventListener("mousedown", this.onGlobalMouseDown);
    window.addEventListener("keydown", this.onGlobalKey);
  },
  unmounted() {
    window.removeEventListener("mousedown", this.onGlobalMouseDown);
    window.removeEventListener("keydown", this.onGlobalKey);
  },
  methods: {
    selectCommitFile, statusLabel, statusClass, splitPath, formatDateTime, dirOf,
    async copyHash() {
      if (!this.info) return;
      const ok = await copyText(this.info.hash);
      this.toast(ok ? "已复制 " + this.info.short : "复制失败");
    },
    toggleSearch() {
      if (this.searchOpen) {
        this.searchOpen = false;
        this.search = "";
        return;
      }
      this.searchOpen = true;
      this.$nextTick(() => {
        const el = this.$el.querySelector(".fl-search-input");
        if (el) { el.focus(); el.select(); }
      });
    },
    onSearchEsc() {
      if (this.search) this.search = "";
      else this.searchOpen = false;
    },
    openMenu(e, kind) {
      e.stopPropagation();
      this.rowMenu = null;
      if (this.menu && this.menu.kind === kind) { this.menu = null; return; }
      const r = e.currentTarget.getBoundingClientRect();
      const w = kind === "sort" ? 196 : 156;
      this.menu = {
        kind,
        x: Math.max(6, Math.min(r.left, window.innerWidth - w - 8)),
        y: r.bottom + 4,
      };
    },
    pick(key) {
      if (this.menu.kind === "sort") {
        this.sort = key;
        try { localStorage.setItem("gitdesk.fileSort", key); } catch { /* ignore */ }
      } else {
        this.view = key;
        try { localStorage.setItem("gitdesk.fileView", key); } catch { /* ignore */ }
      }
      this.menu = null;
    },
    toggleDir(path) {
      this.cursor = "";
      this.rowMenu = null;
      this.setDirOpen(path, this.collapsed.has(path));
    },
    clickFile(path) {
      this.cursor = "";
      this.rowMenu = null;
      selectCommitFile(path);
    },
    absPath(rel) {
      const base = ((this.store.repo && this.store.repo.path) || "").replace(/[\\/]+$/, "");
      return base + "/" + rel;
    },
    allDirs() {
      const set = new Set();
      for (const f of this.store.commitFiles) {
        const parts = f.path.split("/");
        for (let i = 1; i < parts.length; i++) set.add(parts.slice(0, i).join("/"));
      }
      return set;
    },
    rowClick(fn) {
      this.rowMenu = null;
      fn();
    },
    showRowMenu(items, e) {
      const w = 188;
      const h = items.reduce((n, it) => n + (it.sep ? 9 : 30), 0) + 10;
      this.rowMenu = {
        items,
        x: Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8)),
        y: Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8)),
      };
    },
    fileMenu(f, e) {
      this.menu = null;
      this.rowMenu = null;
      this.cursor = "";
      selectCommitFile(f.path);
      const gone = statusLabel(f) === "D";
      const abs = this.absPath(f.path);
      const items = [];
      items.push({ label: "打开当前版本", disabled: gone, act: () => this.rowClick(() => openIn("open", abs)) });
      items.push({ label: "打开已选定版本", disabled: gone, act: () => this.openSelectedVersion(f.path) });
      items.push({ label: this.finderLabel, disabled: gone, act: () => this.rowClick(() => openIn("reveal", abs)) });
      items.push({ label: "复制路径到剪贴板", act: async () => { this.rowMenu = null; const ok = await copyText(abs); this.toast(ok ? "已复制路径" : "复制失败"); } });
      items.push({ label: "在终端中打开", disabled: gone, act: () => this.rowClick(() => openIn("terminal", abs)) });
      if (this.isMac) items.push({ label: "快速查看", disabled: gone, act: () => this.rowClick(() => openIn("quicklook", abs)) });
      if (this.view === "tree") {
        items.push({ sep: true });
        items.push({ label: "全部展开", act: () => { this.rowMenu = null; this.cursor = ""; this.collapsed = new Set(); } });
        items.push({ label: "折叠所有", act: () => { this.rowMenu = null; this.cursor = ""; this.collapsed = this.allDirs(); } });
      }
      this.showRowMenu(items, e);
    },
    async openSelectedVersion(path) {
      this.rowMenu = null;
      const hash = this.store.selectedCommit;
      if (!hash) return;
      const tmp = await showFileAtCommit(hash, path);
      if (tmp) await openIn("open", tmp);
    },
    dirMenu(dirPath, e) {
      this.menu = null;
      this.rowMenu = null;
      this.cursor = "";
      const abs = this.absPath(dirPath);
      const items = [];
      items.push({ label: this.finderLabel, act: () => this.rowClick(() => openIn("reveal", abs)) });
      items.push({ label: "复制路径到剪贴板", act: async () => { this.rowMenu = null; const ok = await copyText(abs); this.toast(ok ? "已复制路径" : "复制失败"); } });
      items.push({ label: "在终端中打开", act: () => this.rowClick(() => openIn("terminal", abs)) });
      items.push({ sep: true });
      items.push({ label: "全部展开", act: () => { this.rowMenu = null; this.cursor = ""; this.collapsed = new Set(); } });
      items.push({ label: "折叠所有", act: () => { this.rowMenu = null; this.cursor = ""; this.collapsed = this.allDirs(); } });
      this.showRowMenu(items, e);
    },
    setDirOpen(path, open) {
      if (this.collapsed.has(path) === !open) return;
      const next = new Set(this.collapsed);
      if (open) next.delete(path); else next.add(path);
      this.collapsed = next;
    },
    focusSelf(e) {
      const t = e.target;
      if (t && t.closest && t.closest("input, textarea, select, button, [contenteditable]")) return;
      this.$el.focus({ preventScroll: true });
    },
    visibleEntries() {
      if (this.view === "tree") {
        return this.treeRows.map((r) => {
          if (r.dir) return { kind: "dir", key: "d:" + r.path, path: r.path, depth: r.depth };
          return { kind: "file", key: "f:" + r.file.path, path: r.file.path, depth: r.depth, parent: dirOf(r.file.path) || null };
        });
      }
      return this.sortedFiles.map((f) => ({ kind: "file", key: "f:" + f.path, path: f.path }));
    },
    currentEntry() {
      const entries = this.visibleEntries();
      const byCursor = entries.find((en) => en.key === this.cursor);
      if (byCursor) return byCursor;
      return entries.find((en) => en.kind === "file" && en.path === this.store.commitPath) || null;
    },
    applyCursor(entry) {
      this.cursor = entry.key;
      if (entry.kind === "file") selectCommitFile(entry.path);
      this.$nextTick(() => {
        const el = this.$el.querySelector(".frow.selected, .fdirrow.selected");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
    moveSel(delta) {
      const entries = this.visibleEntries();
      if (!entries.length) return;
      const curIdx = entries.findIndex((en) => en.key === this.cursor);
      let idx = curIdx >= 0 ? curIdx : entries.findIndex((en) => en.kind === "file" && en.path === this.store.commitPath);
      if (idx < 0) idx = delta > 0 ? -1 : entries.length;
      const next = Math.max(0, Math.min(entries.length - 1, idx + delta));
      if (next === curIdx) return;
      this.applyCursor(entries[next]);
    },
    cursorToParent(entries, cur) {
      let parentPath = null;
      if (cur.kind === "dir") {
        const i = cur.path.lastIndexOf("/");
        parentPath = i === -1 ? null : cur.path.slice(0, i);
      } else {
        parentPath = cur.parent || null;
      }
      if (!parentPath) return;
      const p = entries.find((en) => en.kind === "dir" && en.path === parentPath);
      if (p) this.applyCursor(p);
    },
    moveHorizontal(dir) {
      const entries = this.visibleEntries();
      const cur = this.currentEntry();
      if (!cur || cur.depth == null) return;
      if (dir > 0) {
        if (cur.kind !== "dir") return;
        if (this.collapsed.has(cur.path)) {
          this.setDirOpen(cur.path, true);
          return;
        }
        const curIdx = entries.findIndex((en) => en.key === cur.key);
        const next = entries[curIdx + 1];
        if (next && next.depth > cur.depth) this.applyCursor(next);
        return;
      }
      if (cur.kind === "dir" && !this.collapsed.has(cur.path)) {
        this.setDirOpen(cur.path, false);
        return;
      }
      this.cursorToParent(entries, cur);
    },
    onGlobalMouseDown(e) {
      const t = e.target;
      if (this.menu && !(t.closest && (t.closest(".file-menu") || t.closest(".fl-btn")))) this.menu = null;
      if (this.rowMenu && !(t.closest && t.closest(".row-menu"))) this.rowMenu = null;
    },
    onGlobalKey(e) {
      if (e.key === "Escape") { this.menu = null; this.rowMenu = null; return; }
      if (document.activeElement !== this.$el || this.menu || this.rowMenu) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        this.moveSel(e.key === "ArrowDown" ? 1 : -1);
      } else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        this.moveHorizontal(e.key === "ArrowRight" ? 1 : -1);
      }
    },
  },
};
</script>
