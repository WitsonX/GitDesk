<template>
  <div class="changes" tabindex="-1" @pointerdown="focusSelf">
    <div class="commit-info">
      <div class="ci-top">
        <span class="ci-hash no-hover">{{ info ? info.reflog : "stash" }}</span>
        <span class="ci-subject" :title="info && info.message">{{ info ? info.message : "" }}</span>
        <button class="btn stash-apply" :disabled="store.busy" @click="applyStash">应用…</button>
      </div>
      <div class="ci-meta" v-if="info">
        {{ relDate(info.time) }}<span v-if="info.hash"> · {{ info.hash }}</span>
      </div>
    </div>
    <div class="filelists">
      <div class="fgroup">
        贮藏中的文件改动 <span class="n">{{ store.stashFiles.length }}</span>
        <span class="fl-tools">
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
          <div v-if="r.dir" class="fdirrow" :style="{ paddingLeft: (4 + r.depth * 16) + 'px' }" @click="toggleDir(r.path)">
            <span class="tw"><svg class="chev" :class="{ open: !collapsed.has(r.path) }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg></span>
            <svg class="fico" width="18" height="18" viewBox="0 0 24 24" fill="#93c8f7" stroke="#559ce0" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
            </svg>
            {{ r.name }}
          </div>
          <div v-else class="frow" :style="{ paddingLeft: (4 + r.depth * 16 + 14) + 'px' }" :class="{ selected: r.file.path === store.stashPath }" @click="clickFile(r.file.path)">
            <span class="st" :class="statusClass(r.file)">{{ statusLabel(r.file) }}</span>
            <span class="fname">{{ r.name }}</span>
          </div>
        </template>
      </div>
      <div v-else-if="view === 'multi'" class="flist multi">
        <div class="fl-head no-check"><span class="hlead"></span><span class="hname">文件名</span><span class="hpath">路径</span></div>
        <div class="frow" v-for="f in sortedFiles" :key="f.path" :class="{ selected: f.path === store.stashPath }" @click="clickFile(f.path)">
          <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
          <span class="fname">{{ splitPath(f.path).name }}</span>
          <span class="fpath">{{ dirOf(f.path) }}</span>
        </div>
      </div>
      <div v-else class="flist">
        <div class="frow" v-for="f in sortedFiles" :key="f.path" :class="{ selected: f.path === store.stashPath }" @click="clickFile(f.path)">
          <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
          <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
        </div>
      </div>
      <div class="empty" v-if="!store.stashFiles.length" style="padding:8px">该贮藏没有文件改动</div>
    </div>

    <div v-if="menu" class="ctx-menu file-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <div class="ctx-head">{{ menu.kind === "sort" ? "排序方式" : "显示方式" }}</div>
      <div v-for="opt in menu.kind === 'sort' ? sortOptions : viewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
        <svg class="tick" :class="{ on: (menu.kind === 'sort' ? sort : view) === opt.key }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ opt.label }}
      </div>
    </div>
  </div>
</template>

<script>
import { store, selectStashFile } from "../store.js";
import { statusLabel, statusClass, splitPath, relativeDate } from "../gitutil.js";
import { SORTS, VIEWS, sortLabel, sortFiles, buildTreeRows, dirOf } from "../filelist.js";

function readPref(key, def) {
  try { return localStorage.getItem(key) || def; } catch { return def; }
}

export default {
  name: "StashChanges",
  data() {
    return {
      store,
      sort: readPref("gitdesk.fileSort", "path"),
      view: readPref("gitdesk.fileView", "single"),
      collapsed: new Set(),
      menu: null,
      sortOptions: SORTS,
      viewOptions: VIEWS,
    };
  },
  computed: {
    info() { return this.store.stashes.find((s) => s.reflog === this.store.selectedStash) || null; },
    sortLabel() { return sortLabel(this.sort); },
    sortedFiles() { return sortFiles(this.store.stashFiles, this.sort); },
    treeRows() { return buildTreeRows(this.store.stashFiles, this.collapsed); },
  },
  watch: {
    "store.selectedStash"() { this.collapsed = new Set(); this.menu = null; },
  },
  mounted() { window.addEventListener("mousedown", this.onGlobalMouseDown); },
  unmounted() { window.removeEventListener("mousedown", this.onGlobalMouseDown); },
  methods: {
    selectStashFile, statusLabel, statusClass, splitPath, relativeDate, dirOf,
    relDate(raw) { return relativeDate(raw); },
    applyStash() {
      if (!this.info) return;
      this.store.stashApplyPrompt = { ...this.info };
    },
    openMenu(e, kind) {
      e.stopPropagation();
      if (this.menu && this.menu.kind === kind) { this.menu = null; return; }
      const r = e.currentTarget.getBoundingClientRect();
      const w = kind === "sort" ? 196 : 156;
      this.menu = { kind, x: Math.max(6, Math.min(r.left, window.innerWidth - w - 8)), y: r.bottom + 4 };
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
      const next = new Set(this.collapsed);
      if (next.has(path)) next.delete(path); else next.add(path);
      this.collapsed = next;
    },
    clickFile(path) { selectStashFile(path); },
    focusSelf(e) {
      const t = e.target;
      if (t && t.closest && t.closest("input, textarea, select, button, [contenteditable]")) return;
      this.$el.focus({ preventScroll: true });
    },
    onGlobalMouseDown(e) {
      const t = e.target;
      if (this.menu && !(t.closest && (t.closest(".file-menu") || t.closest(".fl-btn")))) this.menu = null;
    },
  },
};
</script>
