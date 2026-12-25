<template>
  <div class="changes">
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
        本次提交改动 <span class="n">{{ store.commitFiles.length }}</span>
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
              <path v-if="collapsed.has(r.path)" d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" />
              <path v-else d="M6 14l1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />
            </svg>
            {{ r.name }}
          </div>
          <div v-else class="frow" :style="{ paddingLeft: (4 + r.depth * 16 + 14) + 'px' }" :class="{ selected: r.file.path === store.commitPath }" @click="selectCommitFile(r.file.path)">
            <span class="st" :class="statusClass(r.file)">{{ statusLabel(r.file) }}</span>
            <span class="fname">{{ r.name }}</span>
          </div>
        </template>
      </div>
      <div v-else-if="view === 'multi'" class="flist multi">
        <div class="fl-head no-check"><span class="hlead"></span><span class="hname">文件名</span><span class="hpath">路径</span></div>
        <div class="frow" v-for="f in sortedFiles" :key="f.path" :class="{ selected: f.path === store.commitPath }" @click="selectCommitFile(f.path)">
          <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
          <span class="fname">{{ splitPath(f.path).name }}</span>
          <span class="fpath">{{ dirOf(f.path) }}</span>
        </div>
      </div>
      <div v-else class="flist">
        <div class="frow" v-for="f in sortedFiles" :key="f.path" :class="{ selected: f.path === store.commitPath }" @click="selectCommitFile(f.path)">
          <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
          <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
        </div>
      </div>
      <div class="empty" v-if="!store.commitFiles.length" style="padding:8px">该提交无文件改动</div>
    </div>

    <div v-if="menu" class="ctx-menu file-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <div class="ctx-head">{{ menu.kind === "sort" ? "排序方式" : "显示方式" }}</div>
      <div v-for="opt in menu.kind === 'sort' ? sortOptions : viewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
        <span class="box" :class="{ on: (menu.kind === 'sort' ? sort : view) === opt.key }">✓</span>{{ opt.label }}
      </div>
    </div>
  </div>
</template>

<script>
import { store, selectCommitFile, selectedCommitInfo } from "../store.js";
import { statusLabel, statusClass, splitPath, formatDateTime } from "../gitutil.js";
import { copyText } from "../clipboard.js";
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
      menu: null,
      subjectOpen: false,
      sortOptions: SORTS,
      viewOptions: VIEWS,
    };
  },
  computed: {
    info() { return selectedCommitInfo(); },
    longSubject() { return !!this.info && this.info.subject.length > 80; },
    sortLabel() { return sortLabel(this.sort); },
    sortedFiles() { return sortFiles(this.store.commitFiles, this.sort); },
    treeRows() { return buildTreeRows(this.store.commitFiles, this.collapsed); },
  },
  watch: {
    "store.selectedCommit"() {
      this.subjectOpen = false;
      this.collapsed = new Set();
    },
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
      try {
        await copyText(this.info.hash);
        this.toast("已复制 " + this.info.short);
      } catch { this.toast("复制失败"); }
    },
    openMenu(e, kind) {
      e.stopPropagation();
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
      const next = new Set(this.collapsed);
      if (next.has(path)) next.delete(path); else next.add(path);
      this.collapsed = next;
    },
    onGlobalMouseDown(e) {
      if (!this.menu) return;
      if (e.target.closest && (e.target.closest(".file-menu") || e.target.closest(".fl-btn"))) return;
      this.menu = null;
    },
    onGlobalKey(e) {
      if (e.key === "Escape") this.menu = null;
    },
  },
};
</script>
