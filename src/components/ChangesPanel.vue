<template>
  <div class="changes" :class="{ 'dragging-split': dragging }">
    <template v-if="stageView === 'split'">
      <div class="split-head">
        <input type="checkbox" :checked="false" @click.stop.prevent="toggleMany(workRows)" />
        <span class="fl-title">未暂存文件 <span class="n">{{ workRows.length }}</span></span>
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
      <div class="splitwrap" ref="splitwrap">
        <div class="fpane" :style="{ flex: '0 0 ' + (splitRatio * 100) + '%' }">
          <FileGroup mode="unstaged" :files="workRows" :view="view" :sel="selKey" emptyText="工作区干净"
            @select="pickWork" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
        <div class="splitter h" :class="{ active: dragging }" @mousedown.prevent="startSplit"></div>
        <div class="fpane second">
          <div class="split-head sub">
            <input type="checkbox" :checked="stagedRows.length > 0" @click.stop.prevent="toggleMany(stagedRows)" />
            <span class="fl-title">已暂存文件 <span class="n">{{ stagedRows.length }}</span></span>
          </div>
          <FileGroup mode="staged" :files="stagedRows" :view="view" :sel="selKey" emptyText="没有已暂存文件"
            @select="pickStaged" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
      </div>
    </template>

    <div v-else class="filelists fluid" ref="fluidList" @scroll="onFluidScroll">
      <template v-if="stageView === 'fluid'">
        <div class="split-head sticky" ref="fluidBar">
          <input type="checkbox" :checked="fluidOnStaged && stagedRows.length > 0" @click.stop.prevent="toggleFluid" />
          <span class="fl-title">{{ fluidOnStaged ? "已暂存文件" : "未暂存文件" }} <span class="n">{{ fluidOnStaged ? stagedRows.length : workRows.length }}</span></span>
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
        <div class="fsec">
          <FileGroup mode="unstaged" :files="workRows" :view="view" :sel="selKey" emptyText="工作区干净"
            @select="pickWork" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
        <div class="fsec-head" ref="stagedHead">
          <input type="checkbox" :checked="stagedRows.length > 0" @click.stop.prevent="toggleMany(stagedRows)" />
          <span class="fl-title">已暂存文件 <span class="n">{{ stagedRows.length }}</span></span>
        </div>
        <div class="fsec">
          <FileGroup mode="staged" :files="stagedRows" :view="view" :sel="selKey" emptyText="没有已暂存文件"
            @select="pickStaged" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
      </template>
      <template v-else>
        <div class="split-head sticky">
          <input type="checkbox" :checked="noneAllStaged" @click.stop.prevent="toggleMany(pendingRows)" />
          <span class="fl-title">待定的文件 <span class="n">{{ pendingRows.length }}</span></span>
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
        <div class="fsec">
          <FileGroup mode="mixed" :files="pendingRows" :view="view" :sel="selKey" emptyText="工作区干净"
            @select="pickPending" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
      </template>
    </div>

    <div class="commitbox">
      <textarea v-model="message" placeholder="提交信息（必填）…"></textarea>
      <div class="commitrow">
        <label><input type="checkbox" v-model="amend" /> 更改上一次提交</label>
        <button class="btn primary" :disabled="store.busy" @click="commit">提交到 {{ store.repo ? store.repo.branch : "" }}</button>
      </div>
    </div>

    <div v-if="menu" class="ctx-menu file-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <div class="ctx-head">{{ menu.kind === "sort" ? "排序方式" : "显示方式" }}</div>
      <template v-if="menu.kind === 'sort'">
        <div v-for="opt in sortOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
          <span class="box" :class="{ on: sort === opt.key }">✓</span>{{ opt.label }}
        </div>
      </template>
      <template v-else>
        <div v-for="opt in viewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
          <span class="box" :class="{ on: view === opt.key }">✓</span>{{ opt.label }}
        </div>
        <div class="ctx-sep"></div>
        <div v-for="opt in stageViewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
          <span class="box" :class="{ on: stageView === opt.key }">✓</span>{{ opt.label }}
        </div>
      </template>
    </div>
  </div>
</template>

<script>
import { store, stagedFiles, unstagedFiles, untrackedFiles, stage, unstage, selectFile, doCommit } from "../store.js";
import { invoke } from "@tauri-apps/api/core";
import { SORTS, VIEWS, sortLabel, sortFiles } from "../filelist.js";
import FileGroup from "./FileGroup.vue";

const STAGE_VIEWS = [
  { key: "none", label: "无暂存视图" },
  { key: "fluid", label: "灵活暂存视图" },
  { key: "split", label: "分体暂存视图" },
];

function readPref(key, def) {
  try { return localStorage.getItem(key) || def; } catch { return def; }
}

function readRatio() {
  const n = parseFloat(readPref("gitdesk.stageSplit", "0.45"));
  return Number.isFinite(n) ? Math.max(0.15, Math.min(0.85, n)) : 0.45;
}

export default {
  name: "ChangesPanel",
  components: { FileGroup },
  inject: ["toast"],
  data() {
    return {
      store, message: "", amend: false,
      sort: readPref("gitdesk.fileSort", "path"),
      view: readPref("gitdesk.fileView", "single"),
      stageView: readPref("gitdesk.stageView", "fluid"),
      splitRatio: readRatio(),
      dragging: false,
      fluidStaged: false,
      menu: null,
      sortOptions: SORTS,
      viewOptions: VIEWS,
      stageViewOptions: STAGE_VIEWS,
    };
  },
  computed: {
    workPaths() { return new Set([...unstagedFiles(), ...untrackedFiles()].map((f) => f.path)); },
    stagedRows() {
      const list = stagedFiles().map((f) => ({ ...f, staged: true, hasWork: this.workPaths.has(f.path) }));
      return sortFiles(list, this.sort);
    },
    workRows() {
      const list = [...unstagedFiles(), ...untrackedFiles()].map((f) => ({ ...f, staged: false, hasWork: true }));
      return sortFiles(list, this.sort);
    },
    pendingRows() {
      const map = new Map();
      for (const f of stagedFiles()) map.set(f.path, { ...f, staged: true, hasWork: false });
      for (const f of [...unstagedFiles(), ...untrackedFiles()]) {
        if (map.has(f.path)) map.get(f.path).hasWork = true;
        else map.set(f.path, { ...f, staged: false, hasWork: true });
      }
      return sortFiles([...map.values()], this.sort);
    },
    sortLabel() { return sortLabel(this.sort); },
    selKey() { return (store.selectedStaged ? "s:" : "w:") + (store.selectedPath || ""); },
    fluidOnStaged() {
      return this.fluidStaged || (!this.workRows.length && this.stagedRows.length > 0);
    },
    noneAllStaged() {
      return this.pendingRows.length > 0 && this.pendingRows.every((f) => f.staged);
    },
  },
  watch: {
    "store.commitTrigger"() { this.commit(); },
    async amend(val) {
      if (!val) return;
      try {
        const msg = await invoke("head_message");
        if (this.amend) this.message = msg;
      } catch (e) { this.toast(String(e)); this.amend = false; }
    },
    stageView() {
      this.fluidStaged = false;
      this.$nextTick(() => {
        const el = this.$refs.fluidList;
        if (el) el.scrollTop = 0;
      });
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
    pickStaged(f) { selectFile(f.path, true); },
    pickWork(f) { selectFile(f.path, false); },
    pickPending(f) { selectFile(f.path, f.staged && !f.hasWork); },
    async toggleOne(f) {
      if (f.staged) await unstage([f.path]);
      else await stage([f.path]);
    },
    async toggleMany(list) {
      if (!list.length) return;
      if (list.every((f) => f.staged)) await unstage(list.map((f) => f.path));
      else await stage(list.filter((f) => !f.staged).map((f) => f.path));
    },
    toggleFluid() {
      if (this.fluidOnStaged) this.toggleMany(this.stagedRows);
      else this.toggleMany(this.workRows);
    },
    onFluidScroll() {
      const el = this.$refs.fluidList;
      const head = this.$refs.stagedHead;
      if (!el || !head) return;
      const barH = this.$refs.fluidBar ? this.$refs.fluidBar.offsetHeight : 32;
      this.fluidStaged = el.scrollTop + barH >= head.offsetTop;
    },
    startSplit(e) {
      const wrap = this.$refs.splitwrap;
      if (!wrap) return;
      const rect = wrap.getBoundingClientRect();
      this.dragging = true;
      const move = (ev) => {
        const ratio = (ev.clientY - rect.top) / rect.height;
        this.splitRatio = Math.max(0.15, Math.min(0.85, ratio));
      };
      const up = () => {
        this.dragging = false;
        window.removeEventListener("mousemove", move);
        window.removeEventListener("mouseup", up);
        try { localStorage.setItem("gitdesk.stageSplit", String(this.splitRatio)); } catch { /* ignore */ }
      };
      window.addEventListener("mousemove", move);
      window.addEventListener("mouseup", up);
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
      } else if (VIEWS.some((v) => v.key === key)) {
        this.view = key;
        try { localStorage.setItem("gitdesk.fileView", key); } catch { /* ignore */ }
      } else {
        this.stageView = key;
        try { localStorage.setItem("gitdesk.stageView", key); } catch { /* ignore */ }
      }
      this.menu = null;
    },
    onGlobalMouseDown(e) {
      if (!this.menu) return;
      if (e.target.closest && (e.target.closest(".file-menu") || e.target.closest(".fl-btn"))) return;
      this.menu = null;
    },
    onGlobalKey(e) {
      if (e.key === "Escape") this.menu = null;
    },
    async commit() {
      if (!this.message.trim()) { this.toast("请先填写提交信息"); return; }
      if (!this.stagedRows.length) { this.toast("暂存区为空，请先暂存文件"); return; }
      this.store.busy = true;
      try {
        const hash = await doCommit(this.message.trim(), this.amend);
        this.toast("已提交 " + hash);
        this.message = "";
        this.amend = false;
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; }
    },
  },
};
</script>
