<template>
  <div class="changes" :class="{ 'dragging-split': dragging, 'marquee-on': !!marquee }" tabindex="-1" @pointerdown="onRootPointerDown">
    <template v-if="stageView === 'split'">
      <div class="split-head">
        <input type="checkbox" :checked="false" @click.stop.prevent="toggleMany(workRows)" />
        <template v-if="searchOpen">
          <span class="fl-search">
            <input class="fl-search-input" v-model="search" placeholder="搜索文件名 / 路径" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @keydown.esc.stop="onSearchEsc" />
            <span class="fl-search-n">{{ searchMatched }}</span>
            <span v-if="search" class="fl-search-x" @click.stop="search = ''">✕</span>
          </span>
        </template>
        <template v-else>
          <span class="fl-title">未暂存文件 <span class="n">{{ workRows.length }}</span></span>
          <span class="ex-filter-inline" :class="{ on: excludeRules.length }" @mouseenter="showExcludeTip($event)" @mouseleave="tip = null" @click.stop="tip = null; store.excludePrompt = true">
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 5h18l-7 8v5l-4 2v-7L3 5z" /></svg>
            <span v-if="hiddenWorkCount" class="ex-num">{{ hiddenWorkCount }}</span>
          </span>
        </template>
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
      <div class="splitwrap" ref="splitwrap">
        <div class="fpane" :style="{ flex: '0 0 ' + (splitRatio * 100) + '%' }">
          <FileGroup ref="workGroup" mode="unstaged" :files="workRows" :view="view" :selected="selectedKeys" :cursor="cursor" :empty-text="workEmptyText" :sort="sort" :name-ratio="nameRatio" @sort-by="sortByColumn" @col-ratio="setNameRatio" @col-ratio-end="saveNameRatio"
            @select="clickWork" @menu="workMenu" @menu-dir="workDirMenu" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
        <div class="splitter h" :class="{ active: dragging }" @mousedown.prevent="startSplit"></div>
        <div class="fpane second">
          <div class="split-head sub">
            <input :key="(stagedRows.length > 0) ? 'on' : 'off'" type="checkbox" :checked="stagedRows.length > 0" @click.stop.prevent="toggleMany(stagedRows)" />
            <template v-if="searchOpen">
              <span class="fl-search">
                <input class="fl-search-input" v-model="search" placeholder="搜索文件名 / 路径" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @keydown.esc.stop="onSearchEsc" />
                <span class="fl-search-n">{{ searchMatched }}</span>
                <span v-if="search" class="fl-search-x" @click.stop="search = ''">✕</span>
              </span>
            </template>
            <span v-else class="fl-title">已暂存文件 <span class="n">{{ stagedRows.length }}</span></span>
          </div>
          <FileGroup ref="stagedGroup" mode="staged" :files="stagedRows" :view="view" :selected="selectedKeys" :cursor="cursor" :empty-text="stagedEmptyText" :sort="sort" :name-ratio="nameRatio" @sort-by="sortByColumn" @col-ratio="setNameRatio" @col-ratio-end="saveNameRatio"
            @select="clickStaged" @menu="stagedMenu" @menu-dir="stagedDirMenu" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
      </div>
    </template>

    <div v-else class="filelists fluid" ref="fluidList" @scroll="onFluidScroll">
      <template v-if="stageView === 'fluid'">
        <div class="split-head sticky" ref="fluidBar">
          <input :key="(fluidOnStaged && stagedRows.length > 0) ? 'on' : 'off'" type="checkbox" :checked="fluidOnStaged && stagedRows.length > 0" @click.stop.prevent="toggleFluid" />
          <template v-if="searchOpen">
            <span class="fl-search">
              <input class="fl-search-input" v-model="search" placeholder="搜索文件名 / 路径" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @keydown.esc.stop="onSearchEsc" />
              <span class="fl-search-n">{{ searchMatched }}</span>
              <span v-if="search" class="fl-search-x" @click.stop="search = ''">✕</span>
            </span>
          </template>
          <template v-else>
            <span class="fl-title">{{ fluidOnStaged ? "已暂存文件" : "未暂存文件" }} <span class="n">{{ fluidOnStaged ? stagedRows.length : workRows.length }}</span></span>
            <span class="ex-filter-inline" :class="{ on: excludeRules.length }" @mouseenter="showExcludeTip($event)" @mouseleave="tip = null" @click.stop="tip = null; store.excludePrompt = true">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 5h18l-7 8v5l-4 2v-7L3 5z" /></svg>
              <span v-if="hiddenWorkCount" class="ex-num">{{ hiddenWorkCount }}</span>
            </span>
          </template>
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
        <div class="fsec">
          <FileGroup ref="workGroup" mode="unstaged" :files="workRows" :view="view" :selected="selectedKeys" :cursor="cursor" :empty-text="workEmptyText" :sort="sort" :name-ratio="nameRatio" @sort-by="sortByColumn" @col-ratio="setNameRatio" @col-ratio-end="saveNameRatio"
            @select="clickWork" @menu="workMenu" @menu-dir="workDirMenu" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
        <div class="fsec-head" ref="stagedHead">
          <input :key="(stagedRows.length > 0) ? 'on' : 'off'" type="checkbox" :checked="stagedRows.length > 0" @click.stop.prevent="toggleMany(stagedRows)" />
          <span class="fl-title">已暂存文件 <span class="n">{{ stagedRows.length }}</span></span>
        </div>
        <div class="fsec">
          <FileGroup ref="stagedGroup" mode="staged" :files="stagedRows" :view="view" :selected="selectedKeys" :cursor="cursor" :empty-text="stagedEmptyText" :sort="sort" :name-ratio="nameRatio" @sort-by="sortByColumn" @col-ratio="setNameRatio" @col-ratio-end="saveNameRatio"
            @select="clickStaged" @menu="stagedMenu" @menu-dir="stagedDirMenu" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
      </template>
      <template v-else>
        <div class="split-head sticky">
          <input :key="noneAllStaged ? 'on' : 'off'" type="checkbox" :checked="noneAllStaged" @click.stop.prevent="toggleMany(pendingRows)" />
          <template v-if="searchOpen">
            <span class="fl-search">
              <input class="fl-search-input" v-model="search" placeholder="搜索文件名 / 路径" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @keydown.esc.stop="onSearchEsc" />
              <span class="fl-search-n">{{ searchMatched }}</span>
              <span v-if="search" class="fl-search-x" @click.stop="search = ''">✕</span>
            </span>
          </template>
          <template v-else>
            <span class="fl-title">待定的文件 <span class="n">{{ pendingRows.length }}</span></span>
            <span class="ex-filter-inline" :class="{ on: excludeRules.length }" @mouseenter="showExcludeTip($event)" @mouseleave="tip = null" @click.stop="tip = null; store.excludePrompt = true">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 5h18l-7 8v5l-4 2v-7L3 5z" /></svg>
              <span v-if="hiddenWorkCount" class="ex-num">{{ hiddenWorkCount }}</span>
            </span>
          </template>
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
        <div class="fsec">
          <FileGroup ref="pendingGroup" mode="mixed" :files="pendingRows" :view="view" :selected="selectedKeys" :cursor="cursor" :empty-text="workEmptyText" :sort="sort" :name-ratio="nameRatio" @sort-by="sortByColumn" @col-ratio="setNameRatio" @col-ratio-end="saveNameRatio"
            @select="clickPending" @menu="pendingMenu" @menu-dir="pendingDirMenu" @toggle="toggleOne" @toggle-files="toggleMany" />
        </div>
      </template>
    </div>

    <div class="commitbox" :class="{ confirming: confirmUndo }">
      <textarea v-model="message" placeholder="提交信息（必填）…" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"></textarea>
      <div v-if="confirmUndo" class="commitconfirm">
        <span>撤销上一次提交？改动会保留在暂存区。</span>
        <button class="btn" @click="confirmUndo = false">取消</button>
        <button class="btn danger" :disabled="store.busy" @click="undoLast">确认撤销</button>
      </div>
      <div class="commitrow">
        <label class="commitopt tip-left" :class="{ disabled: !store.commits.length }" data-tip="更改上一次提交（Amend）&#10;把本次更改并入上一次提交，并替换提交信息"><input type="checkbox" v-model="amend" :disabled="!store.commits.length" /> 更改上次</label>
        <button class="commit-undo tip-left" data-tip="撤销上次提交（Undo）&#10;回退到上一个提交，改动保留在暂存区&#10;已推送到远端的提交会先提示更稳妥的处理方式" :disabled="store.busy || store.commits.length < 2" @click="askUndo">撤销上次</button>
        <button class="btn primary" data-tip="提交（Commit）&#10;把暂存区的更改提交到当前分支" :disabled="store.busy" @click="commit">提交</button>
        <button class="btn primary tip-right" :data-tip="store.repo && !store.repo.has_remote ? '提交并推送（Commit &amp; Push）\n当前仓库未配置远端' : '提交并推送（Commit &amp; Push）\n先提交暂存区的更改，再把当前分支推送到远端'" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="commitAndPush">提交并推送</button>
      </div>
    </div>

    <div v-if="confirmFile" class="overlay" @mousedown.self="closeFileConfirm" @keydown.esc="closeFileConfirm">
      <div class="modal confirm-modal" ref="confirmModal" tabindex="-1">
        <div class="modal-head">
          <span class="t">{{ confirmFile.title }}</span>
          <button class="x" title="关闭" :disabled="store.busy" @click="closeFileConfirm">✕</button>
        </div>
        <div class="modal-body">
          <div class="confirm-text">{{ confirmFile.text }}</div>
        </div>
        <div class="modal-foot">
          <span class="grow"></span>
          <button type="button" class="btn" :disabled="store.busy" @click="closeFileConfirm">取消</button>
          <button type="button" class="btn danger" :disabled="store.busy" @click="runFileConfirm">{{ store.busy ? "正在处理…" : confirmFile.okLabel }}</button>
        </div>
      </div>
    </div>

    <div v-if="menu" class="ctx-menu file-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <div class="ctx-head">{{ menu.kind === "sort" ? "排序方式" : "显示方式" }}</div>
      <template v-if="menu.kind === 'sort'">
        <div v-for="opt in sortOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
          <svg class="tick" :class="{ on: sort === opt.key }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ opt.label }}
        </div>
      </template>
      <template v-else>
        <div v-for="opt in viewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
          <svg class="tick" :class="{ on: view === opt.key }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ opt.label }}
        </div>
        <div class="ctx-sep"></div>
        <div v-for="opt in stageViewOptions" :key="opt.key" class="ctx-check" @click="pick(opt.key)">
          <svg class="tick" :class="{ on: stageView === opt.key }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ opt.label }}
        </div>
      </template>
    </div>

    <div v-if="rowMenu" class="ctx-menu file-menu row-menu" :style="{ left: rowMenu.x + 'px', top: rowMenu.y + 'px' }" @mousedown.stop>
      <template v-for="(it, i) in rowMenu.items" :key="i">
        <div v-if="it.sep" class="ctx-sep"></div>
        <div v-else class="ctx-item" :class="{ danger: it.danger, disabled: it.disabled }" @click="!it.disabled && it.act()">{{ it.label }}</div>
      </template>
    </div>
    <div v-if="marquee" class="marquee" :style="marqueeStyle"></div>
    <div v-if="tip" class="tip-bubble below multi" :style="{ left: tip.x + 'px', top: tip.y + 'px' }">{{ tip.text }}</div>
  </div>
</template>

<script>
import { store, stagedFiles, unstagedFiles, untrackedFiles, stage, unstage, selectFile, doCommit, doPush, undoLastCommit, revertCommit, getPushedInfo, showSyncPrompt, openIn, ignorePaths, stopTracking, removePaths, resetPaths, copyText } from "../store.js";
import { invoke } from "@tauri-apps/api/core";
import { SORTS, VIEWS, sortLabel, sortFiles } from "../filelist.js";
import { parseExcludeRules, createExcludeMatcher } from "../excludeRules.js";
import { statusLabel } from "../gitutil.js";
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

function readNameRatio() {
  const n = parseFloat(readPref("gitdesk.fileNameRatio", "0.565"));
  return Number.isFinite(n) ? Math.max(0.15, Math.min(0.85, n)) : 0.565;
}

export default {
  name: "ChangesPanel",
  components: { FileGroup },
  inject: ["toast"],
  data() {
    return {
      store, message: "", amend: false, skipAmendCheck: false,
      sort: readPref("gitdesk.fileSort", "path"),
      view: readPref("gitdesk.fileView", "single"),
      stageView: readPref("gitdesk.stageView", "fluid"),
      splitRatio: readRatio(),
      nameRatio: readNameRatio(),
      search: "",
      searchOpen: false,
      dragging: false,
      fluidStaged: false,
      cursor: "",
      selectedKeys: store.selectedPath ? [(store.selectedStaged ? "s:" : "w:") + store.selectedPath] : [],
      anchorKey: store.selectedPath ? (store.selectedStaged ? "s:" : "w:") + store.selectedPath : "",
      rowMenu: null,
      confirmUndo: false,
      confirmFile: null,
      marquee: null,
      marqueeDrag: false,
      suppressClick: false,
      menu: null,
      tip: null,
      sortOptions: SORTS,
      viewOptions: VIEWS,
      stageViewOptions: STAGE_VIEWS,
    };
  },
  computed: {
    isMac() { return /Mac/i.test(navigator.userAgent); },
    finderLabel() { return /Windows/i.test(navigator.userAgent) ? "在资源管理器中显示" : "在访达中显示"; },
    workPaths() { return new Set([...unstagedFiles(), ...untrackedFiles()].map((f) => f.path)); },
    searchKey() { return this.search.trim().toLowerCase(); },
    workEmptyText() {
      if (store.entriesLoading) return "正在加载…";
      if (this.searchKey && (unstagedFiles().length || untrackedFiles().length)) return "没有匹配的文件";
      return "工作区干净";
    },
    stagedEmptyText() {
      if (store.entriesLoading) return "正在加载…";
      if (this.searchKey && stagedFiles().length) return "没有匹配的文件";
      return "没有已暂存文件";
    },
    searchMatched() {
      if (this.stageView === "none") return this.pendingRows.length;
      return this.workRows.length + this.stagedRows.length;
    },
    stagedRows() {
      const list = stagedFiles().map((f) => ({ ...f, staged: true, hasWork: this.workPaths.has(f.path) }));
      return this.filterSearch(sortFiles(list, this.sort));
    },
    excludeRules() { return parseExcludeRules(this.store.excludeRulesText); },
    excludeMatcher() { return createExcludeMatcher(this.excludeRules); },
    allWorkRows() {
      const list = [...unstagedFiles(), ...untrackedFiles()].map((f) => ({ ...f, staged: false, hasWork: true }));
      return sortFiles(list, this.sort);
    },
    workRows() {
      // 排除规则只过滤未暂存列表的显示，不影响 Git 状态与已暂存文件
      const base = this.excludeRules.length ? this.allWorkRows.filter((f) => !this.excludeMatcher(f.path)) : this.allWorkRows;
      return this.filterSearch(base);
    },
    hiddenWorkFiles() {
      if (!this.excludeRules.length) return [];
      const match = this.excludeMatcher;
      return this.allWorkRows.filter((f) => match(f.path));
    },
    hiddenWorkCount() { return this.hiddenWorkFiles.length; },
    excludeTip() {
      if (!this.excludeRules.length) return "排除的文件 / 目录\n按规则隐藏未暂存文件（点击查看规则）";
      const n = this.hiddenWorkCount;
      if (!n) return `排除的文件 / 目录 · ${this.excludeRules.length} 条规则\n当前没有命中未暂存文件（点击查看规则）`;
      const preview = this.hiddenWorkFiles.slice(0, 8).map((f) => f.path).join("\n");
      const more = n > 8 ? `\n… 以及另外 ${n - 8} 个，点击查看全部` : "";
      return `已隐藏 ${n} 个未暂存文件（点击查看规则）：\n${preview}${more}`;
    },
    pendingRows() {
      const map = new Map();
      for (const f of stagedFiles()) map.set(f.path, { ...f, staged: true, hasWork: false });
      for (const f of [...unstagedFiles(), ...untrackedFiles()]) {
        if (map.has(f.path)) map.get(f.path).hasWork = true;
        else map.set(f.path, { ...f, staged: false, hasWork: true });
      }
      const match = this.excludeMatcher;
      const list = this.excludeRules.length ? [...map.values()].filter((f) => f.staged || !match(f.path)) : [...map.values()];
      return this.filterSearch(sortFiles(list, this.sort));
    },
    sortLabel() { return sortLabel(this.sort); },
    marqueeStyle() {
      const m = this.marquee;
      return { left: m.left + "px", top: m.top + "px", width: (m.right - m.left) + "px", height: (m.bottom - m.top) + "px" };
    },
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
      if (!val) { this.skipAmendCheck = false; return; }
      if (this.skipAmendCheck) { this.skipAmendCheck = false; return; }
      if (!this.store.commits.length) {
        this.amend = false;
        this.toast("当前仓库还没有提交，无法更改上一次提交");
        return;
      }
      const prevMessage = this.message;
      const info = await getPushedInfo();
      if (!this.amend) return;
      if (info && info.pushed) {
        // 已推送的提交被 amend 后会换哈希，先提醒并给出安全选项
        this.amend = false;
        this.message = prevMessage;
        this.store.rewritePrompt = {
          kind: "amend",
          ...info,
          confirm: async () => {
            const msg = await invoke("head_message");
            this.message = msg;
            this.skipAmendCheck = true;
            this.amend = true;
          },
          safe: () => {
            this.amend = false;
            this.message = prevMessage;
            this.toast("已改为新增提交，请填写新的提交信息");
          },
        };
        return;
      }
      try {
        const msg = await invoke("head_message");
        if (this.amend) this.message = msg;
      } catch (e) { this.toast(String(e)); this.amend = false; }
    },
    stageView() {
      this.fluidStaged = false;
      this.cursor = "";
      this.selectedKeys = [];
      this.anchorKey = "";
      this.rowMenu = null;
      this.$nextTick(() => {
        const el = this.$refs.fluidList;
        if (el) el.scrollTop = 0;
      });
    },
    view() {
      this.cursor = "";
      this.rowMenu = null;
    },
    "store.repo.path"(val, old) {
      if (val === old) return;
      this.cursor = "";
      this.selectedKeys = [];
      this.anchorKey = "";
      this.rowMenu = null;
      this.confirmUndo = false;
      this.confirmFile = null;
      this.skipAmendCheck = false;
      this.search = "";
      this.searchOpen = false;
    },
    confirmFile(val) {
      if (!val) return;
      this.$nextTick(() => { if (this.$refs.confirmModal) this.$refs.confirmModal.focus(); });
    },
  },
  mounted() {
    window.addEventListener("mousedown", this.onGlobalMouseDown);
    window.addEventListener("keydown", this.onGlobalKey);
  },
  unmounted() {
    window.removeEventListener("mousedown", this.onGlobalMouseDown);
    window.removeEventListener("keydown", this.onGlobalKey);
    if (this._marqueeCleanup) this._marqueeCleanup();
  },
  methods: {
    filterSearch(list) {
      const q = this.searchKey;
      if (!q) return list;
      return list.filter((f) => f.path.toLowerCase().includes(q));
    },
    pickStaged(f) { selectFile(f.path, true); },
    pickWork(f) { selectFile(f.path, false); },
    pickPending(f) { selectFile(f.path, f.staged && !f.hasWork); },
    keyForGroup(f, group) {
      if (group === "staged") return "s:" + f.path;
      if (group === "work") return "w:" + f.path;
      return (f.staged && !f.hasWork ? "s:" : "w:") + f.path;
    },
    pickIn(group, f) {
      if (group === "staged") this.pickStaged(f);
      else if (group === "work") this.pickWork(f);
      else this.pickPending(f);
    },
    clickStaged(f, e) { this.onFileClick(f, e, "staged"); },
    clickWork(f, e) { this.onFileClick(f, e, "work"); },
    clickPending(f, e) { this.onFileClick(f, e, "mixed"); },
    onFileClick(f, e, group) {
      if (this.suppressClick) { this.suppressClick = false; return; }
      const key = this.keyForGroup(f, group);
      if (e && e.shiftKey && this.rangeSelect(key, group)) {
        this.pickIn(group, f);
        return;
      }
      this.cursor = "";
      this.rowMenu = null;
      this.selectedKeys = [key];
      this.anchorKey = key;
      this.pickIn(group, f);
    },
    rangeSelect(targetKey, group) {
      const entries = this.visibleEntries().filter((en) => en.group === group && (en.kind === "dir" || en.kind === "file"));
      let a = entries.findIndex((en) => en.key === this.anchorKey);
      const b = entries.findIndex((en) => en.key === targetKey);
      if (b < 0) return false;
      if (a < 0) {
        a = entries.findIndex((en) => en.kind === "file" && en.key === this.selKey);
        if (a < 0) return false;
        this.anchorKey = entries[a].key;
      }
      const [lo, hi] = a <= b ? [a, b] : [b, a];
      this.selectedKeys = entries.slice(lo, hi + 1).filter((en) => en.kind === "file").map((en) => en.key);
      this.cursor = "";
      return true;
    },
    selectedFileEntries() {
      const set = new Set(this.selectedKeys);
      return this.visibleEntries().filter((en) => en.kind === "file" && set.has(en.key));
    },
    async toggleOne(f) {
      const wasStaged = f.staged;
      if (wasStaged) await unstage([f.path]);
      else await stage([f.path]);
      const oldS = "s:" + f.path, oldW = "w:" + f.path;
      const to = (wasStaged ? "w:" : "s:") + f.path;
      if (this.selectedKeys.includes(oldS) || this.selectedKeys.includes(oldW)) {
        const next = [];
        for (const k of this.selectedKeys) {
          const nk = (k === oldS || k === oldW) ? to : k;
          if (!next.includes(nk)) next.push(nk);
        }
        this.selectedKeys = next;
      }
      if (this.anchorKey === oldS || this.anchorKey === oldW) this.anchorKey = to;
      if (this.cursor === oldS || this.cursor === oldW) this.cursor = to;
      if (this.store.selectedPath === f.path) selectFile(f.path, !wasStaged);
    },
    async applyStage(entries, wantStaged) {
      const list = entries.filter((en) => en.file.staged !== wantStaged);
      if (!list.length) return;
      const paths = list.map((en) => en.file.path);
      if (wantStaged) await stage(paths);
      else await unstage(paths);
      const prefix = wantStaged ? "s:" : "w:";
      const moved = new Set(paths);
      const remap = (k) => {
        const p = k.slice(2);
        return moved.has(p) ? prefix + p : k;
      };
      const next = [];
      for (const k of this.selectedKeys) {
        const nk = remap(k);
        if (!next.includes(nk)) next.push(nk);
      }
      this.selectedKeys = next;
      if (this.anchorKey) this.anchorKey = remap(this.anchorKey);
      if (this.store.selectedPath && moved.has(this.store.selectedPath)) {
        selectFile(this.store.selectedPath, wantStaged);
      }
    },
    groupRef(group) {
      return group === "work" ? "workGroup" : group === "staged" ? "stagedGroup" : "pendingGroup";
    },
    async toggleSelected() {
      if (this.cursor) {
        const entry = this.currentEntry();
        if (!entry) return;
        if (entry.kind === "file") { await this.toggleOne(entry.file); return; }
        const g = this.$refs[this.groupRef(entry.group)];
        if (g && typeof g.dirFiles === "function") await this.toggleMany(g.dirFiles(entry.path));
        return;
      }
      const entries = this.selectedFileEntries();
      if (!entries.length) return;
      const allStaged = entries.every((en) => en.file.staged);
      await this.applyStage(entries, !allStaged);
    },
    workMenu(f, e) { this.openFileMenu(f, e, "work"); },
    stagedMenu(f, e) { this.openFileMenu(f, e, "staged"); },
    pendingMenu(f, e) { this.openFileMenu(f, e, "mixed"); },
    openFileMenu(f, e, group) {
      this.menu = null;
      const key = this.keyForGroup(f, group);
      this.cursor = "";
      if (!this.selectedKeys.includes(key)) {
        this.selectedKeys = [key];
        this.anchorKey = key;
      }
      this.pickIn(group, f);
      const entries = this.selectedFileEntries();
      const byPath = new Map();
      for (const en of entries) byPath.set(en.file.path, en.file);
      const files = [...byPath.values()];
      if (!files.length) return;
      const untracked = files.filter((x) => x.x === "?" && x.y === "?");
      const tracked = files.filter((x) => !(x.x === "?" && x.y === "?"));
      const resettable = files.filter((x) => {
        const l = statusLabel(x);
        return l !== "?" && l !== "A";
      });
      const first = files[0];
      const firstGone = statusLabel(first) === "D";
      const items = [];
      items.push({ label: "打开", disabled: firstGone, act: () => this.openSelectedWith("open", first) });
      items.push({ label: this.finderLabel, disabled: firstGone, act: () => this.openSelectedWith("reveal", first) });
      items.push({ label: "复制路径到剪贴板", act: () => this.copySelectedPaths(files) });
      items.push({ label: "在终端中打开", disabled: firstGone, act: () => this.openSelectedWith("terminal", first) });
      if (this.isMac) items.push({ label: "快速查看", disabled: firstGone, act: () => this.openSelectedWith("quicklook", first) });
      items.push({ sep: true });
      const unstaged = entries.filter((en) => !en.file.staged);
      const staged = entries.filter((en) => en.file.staged);
      if (unstaged.length) {
        items.push({
          label: unstaged.length > 1 ? `暂存 ${unstaged.length} 个文件` : "暂存",
          act: () => { this.rowMenu = null; this.applyStage(unstaged, true); },
        });
      }
      if (staged.length) {
        items.push({
          label: staged.length > 1 ? `取消暂存 ${staged.length} 个文件` : "取消暂存",
          act: () => { this.rowMenu = null; this.applyStage(staged, false); },
        });
      }
      items.push({ sep: true });
      if (untracked.length) {
        items.push({
          label: untracked.length > 1 ? `忽略 ${untracked.length} 个文件…` : "忽略…",
          act: () => this.ignoreSelected(untracked),
        });
      }
      if (tracked.length) {
        items.push({
          label: tracked.length > 1 ? `停止追踪 ${tracked.length} 个文件` : "停止追踪",
          act: () => this.stopTrackingSelected(tracked),
        });
      }
      items.push({
        label: files.length > 1 ? `移除 ${files.length} 个文件…` : "移除…",
        danger: true,
        act: () => this.askRemoveFiles(files),
      });
      if (resettable.length) {
        items.push({
          label: resettable.length > 1 ? `重置 ${resettable.length} 个文件…` : "重置…",
          danger: true,
          act: () => this.askResetFiles(resettable),
        });
      }
      if (this.view === "tree") {
        items.push({ sep: true });
        items.push({ label: "全部展开", act: () => { this.rowMenu = null; this.expandAllDirs(); } });
        items.push({ label: "折叠所有", act: () => { this.rowMenu = null; this.collapseAllDirs(); } });
      }
      const w = 188;
      const h = items.reduce((n, it) => n + (it.sep ? 9 : 30), 0) + 10;
      this.rowMenu = {
        items,
        x: Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8)),
        y: Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8)),
      };
    },
    workDirMenu(path, e) { this.openDirMenu(path, e, "work"); },
    stagedDirMenu(path, e) { this.openDirMenu(path, e, "staged"); },
    pendingDirMenu(path, e) { this.openDirMenu(path, e, "mixed"); },
    openDirMenu(dirPath, e, group) {
      this.menu = null;
      this.cursor = "";
      const g = this.$refs[this.groupRef(group)];
      const files = g && typeof g.dirFiles === "function" ? g.dirFiles(dirPath) : [];
      const entries = files.map((file) => ({ kind: "file", file, group }));
      const untracked = files.filter((x) => x.x === "?" && x.y === "?");
      const tracked = files.filter((x) => !(x.x === "?" && x.y === "?"));
      const resettable = files.filter((x) => {
        const l = statusLabel(x);
        return l !== "?" && l !== "A";
      });
      const abs = this.absPath(dirPath);
      const items = [];
      items.push({ label: "打开", act: () => { this.rowMenu = null; openIn("open", abs); } });
      items.push({ label: this.finderLabel, act: () => { this.rowMenu = null; openIn("reveal", abs); } });
      items.push({ label: "复制路径到剪贴板", act: async () => { this.rowMenu = null; const ok = await copyText(abs); this.toast(ok ? "已复制路径" : "复制失败"); } });
      items.push({ label: "在终端中打开", act: () => { this.rowMenu = null; openIn("terminal", abs); } });
      if (this.isMac) items.push({ label: "快速查看", act: () => { this.rowMenu = null; openIn("quicklook", abs); } });
      items.push({ sep: true });
      const unstaged = entries.filter((en) => !en.file.staged);
      const staged = entries.filter((en) => en.file.staged);
      if (unstaged.length) {
        items.push({
          label: unstaged.length > 1 ? `暂存 ${unstaged.length} 个文件` : "暂存",
          act: () => { this.rowMenu = null; this.applyStage(unstaged, true); },
        });
      }
      if (staged.length) {
        items.push({
          label: staged.length > 1 ? `取消暂存 ${staged.length} 个文件` : "取消暂存",
          act: () => { this.rowMenu = null; this.applyStage(staged, false); },
        });
      }
      items.push({ sep: true });
      if (tracked.length) {
        items.push({
          label: tracked.length > 1 ? `停止追踪 ${tracked.length} 个文件` : "停止追踪",
          act: () => this.stopTrackingSelected(tracked),
        });
      }
      if (files.length) {
        items.push({
          label: files.length > 1 ? `移除 ${files.length} 个文件…` : "移除…",
          danger: true,
          act: () => this.askRemoveFiles(files),
        });
      }
      if (resettable.length) {
        items.push({
          label: resettable.length > 1 ? `重置 ${resettable.length} 个文件…` : "重置…",
          danger: true,
          act: () => this.askResetFiles(resettable),
        });
      }
      if (untracked.length) {
        items.push({ sep: true });
        items.push({ label: "忽略此目录…", act: () => this.ignoreDir(dirPath, untracked) });
      }
      const w = 188;
      const h = items.reduce((n, it) => n + (it.sep ? 9 : 30), 0) + 10;
      this.rowMenu = {
        items,
        x: Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8)),
        y: Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8)),
      };
    },
    async ignoreDir(dirPath, files) {
      this.rowMenu = null;
      const paths = files.map((f) => f.path);
      this.store.busy = true;
      try {
        const n = await ignorePaths([dirPath + "/"]);
        this.toast(n > 0 ? `已忽略目录「${dirPath}」（写入 .gitignore）` : `目录「${dirPath}」已在 .gitignore 中`);
        this.dropSelection(paths);
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; }
    },
    absPath(rel) {
      const base = (this.store.repo.path || "").replace(/[\\/]+$/, "");
      return base + "/" + rel;
    },
    dropSelection(paths) {
      const set = new Set(paths);
      this.selectedKeys = this.selectedKeys.filter((k) => !set.has(k.slice(2)));
      if (this.anchorKey && set.has(this.anchorKey.slice(2))) this.anchorKey = "";
      if (this.store.selectedPath && set.has(this.store.selectedPath)) {
        this.store.selectedPath = null;
        this.store.diff = "";
      }
    },
    openSelectedWith(kind, f) {
      this.rowMenu = null;
      if (!f) return;
      openIn(kind, this.absPath(f.path));
    },
    async copySelectedPaths(files) {
      this.rowMenu = null;
      const ok = await copyText(files.map((f) => this.absPath(f.path)).join("\n"));
      if (!ok) { this.toast("复制失败"); return; }
      this.toast(files.length > 1 ? `已复制 ${files.length} 个文件路径` : "已复制路径");
    },
    async ignoreSelected(files) {
      this.rowMenu = null;
      const paths = files.map((f) => f.path);
      this.store.busy = true;
      try {
        const n = await ignorePaths(paths);
        this.toast(n > 0 ? `已忽略 ${n} 个文件（写入 .gitignore）` : "已在 .gitignore 中忽略");
        this.dropSelection(paths);
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; }
    },
    async stopTrackingSelected(files) {
      this.rowMenu = null;
      const paths = files.map((f) => f.path);
      this.store.busy = true;
      try {
        await stopTracking(paths);
        this.toast(`已停止追踪 ${paths.length} 个文件，本地文件保留`);
        this.dropSelection(paths);
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; }
    },
    askRemoveFiles(files) {
      this.rowMenu = null;
      const paths = files.map((f) => f.path);
      const n = paths.length;
      this.confirmFile = {
        title: "删除文件",
        text: n > 1 ? `从磁盘删除 ${n} 个文件？此操作不可撤销。` : `从磁盘删除「${paths[0]}」？此操作不可撤销。`,
        okLabel: "确认删除",
        run: async () => {
          await removePaths(paths);
          this.toast(n > 1 ? `已删除 ${n} 个文件` : "已删除文件");
          this.dropSelection(paths);
        },
      };
    },
    askResetFiles(files) {
      this.rowMenu = null;
      const paths = files.map((f) => f.path);
      const n = paths.length;
      this.confirmFile = {
        title: "丢弃未提交更改",
        text: n > 1 ? `丢弃 ${n} 个文件的未提交更改？将恢复到上次提交，无法撤销。` : `丢弃「${paths[0]}」的未提交更改？将恢复到上次提交，无法撤销。`,
        okLabel: "确认重置",
        run: async () => {
          await resetPaths(paths);
          this.toast(n > 1 ? `已重置 ${n} 个文件` : "已重置文件");
          this.dropSelection(paths);
        },
      };
    },
    closeFileConfirm() {
      if (this.store.busy) return;
      this.confirmFile = null;
    },
    async runFileConfirm() {
      const c = this.confirmFile;
      if (!c || this.store.busy) return;
      this.store.busy = true;
      try {
        await c.run();
        this.confirmFile = null;
      } catch (e) {
        this.toast(String(e));
        this.confirmFile = null;
      } finally { this.store.busy = false; }
    },
    allGroups() {
      return ["workGroup", "stagedGroup", "pendingGroup"].map((r) => this.$refs[r]).filter(Boolean);
    },
    expandAllDirs() {
      for (const g of this.allGroups()) if (g.expandAll) g.expandAll();
    },
    collapseAllDirs() {
      for (const g of this.allGroups()) if (g.collapseAll) g.collapseAll();
    },
    onRootPointerDown(e) {
      this.focusSelf(e);
      if (e.button !== 0) return;
      const t = e.target;
      if (!t || !t.closest) return;
      if (t.closest("input, textarea, select, button, [contenteditable], .file-menu, .row-menu, .fl-tools, .fl-head, .split-head, .fsec-head, .splitter, .commitbox")) return;
      const wrap = t.closest(".fgwrap");
      if (!wrap) return;
      const ref = ["workGroup", "stagedGroup", "pendingGroup"].find((r) => {
        const g = this.$refs[r];
        return g && g.$el === wrap;
      });
      if (!ref) return;
      const start = { x: e.clientX, y: e.clientY };
      let active = false;
      const move = (ev) => {
        const dx = ev.clientX - start.x;
        const dy = ev.clientY - start.y;
        if (!active) {
          if (Math.abs(dx) < 4 && Math.abs(dy) < 4) return;
          active = true;
          this.marqueeDrag = true;
          this.rowMenu = null;
          this.cursor = "";
          try { window.getSelection()?.removeAllRanges(); } catch { /* ignore */ }
        }
        const left = Math.min(start.x, ev.clientX);
        const right = Math.max(start.x, ev.clientX);
        const top = Math.min(start.y, ev.clientY);
        const bottom = Math.max(start.y, ev.clientY);
        this.marquee = { left, top, right, bottom };
        const keys = [];
        wrap.querySelectorAll("[data-fkey]").forEach((el) => {
          const r = el.getBoundingClientRect();
          if (r.right < left || r.left > right || r.bottom < top || r.top > bottom) return;
          keys.push(el.getAttribute("data-fkey"));
        });
        this.selectedKeys = keys;
      };
      const cleanup = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        window.removeEventListener("pointercancel", up);
        this._marqueeCleanup = null;
      };
      const up = () => {
        cleanup();
        if (!active) return;
        this.marqueeDrag = false;
        this.marquee = null;
        this.suppressClick = true;
        setTimeout(() => { this.suppressClick = false; }, 60);
        const keys = this.selectedKeys;
        if (!keys.length) { this.anchorKey = ""; return; }
        this.anchorKey = keys[0];
        const en = this.visibleEntries().find((it) => it.kind === "file" && it.key === keys[0]);
        if (en) this.pickIn(en.group, en.file);
      };
      if (this._marqueeCleanup) this._marqueeCleanup();
      this._marqueeCleanup = cleanup;
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
      window.addEventListener("pointercancel", up);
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
    sortByColumn(base) {
      const next = this.sort === base || this.sort === base + "-desc" ? (this.sort === base ? base + "-desc" : base) : base;
      this.sort = next;
      try { localStorage.setItem("gitdesk.fileSort", next); } catch { /* ignore */ }
    },
    setNameRatio(r) { this.nameRatio = r; },
    saveNameRatio() {
      try { localStorage.setItem("gitdesk.fileNameRatio", String(this.nameRatio)); } catch { /* ignore */ }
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
      if (!this.menu && !this.rowMenu) return;
      if (e.target.closest && (e.target.closest(".file-menu") || e.target.closest(".fl-btn") || e.target.closest(".row-menu"))) return;
      this.menu = null;
      this.rowMenu = null;
    },
    focusSelf(e) {
      const t = e.target;
      if (t && t.closest && t.closest("input, textarea, select, button, [contenteditable]")) return;
      this.$el.focus({ preventScroll: true });
    },
    visibleEntries() {
      const pick = (ref, group) => {
        const g = this.$refs[ref];
        return g && typeof g.visibleRows === "function"
          ? g.visibleRows().map((r) => ({ ...r, group }))
          : [];
      };
      if (this.stageView === "none") return pick("pendingGroup", "mixed");
      return [...pick("workGroup", "work"), ...pick("stagedGroup", "staged")];
    },
    currentEntry() {
      const entries = this.visibleEntries();
      const byCursor = entries.find((en) => en.key === this.cursor);
      if (byCursor) return byCursor;
      return entries.find((en) => en.kind === "file" && en.key === this.selKey) || null;
    },
    applyCursor(entry) {
      this.cursor = entry.key;
      this.rowMenu = null;
      if (entry.kind === "file") {
        this.selectedKeys = [entry.key];
        this.anchorKey = entry.key;
        this.pickIn(entry.group, entry.file);
      }
      this.$nextTick(() => {
        const el = this.$el.querySelector(".frow.selected, .fdirrow.selected");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
    moveSel(delta) {
      const entries = this.visibleEntries();
      if (!entries.length) return;
      const curIdx = entries.findIndex((en) => en.key === this.cursor);
      let idx = curIdx >= 0 ? curIdx : entries.findIndex((en) => en.kind === "file" && en.key === this.selKey);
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
      const p = entries.find((en) => en.kind === "dir" && en.path === parentPath && en.group === cur.group);
      if (p) this.applyCursor(p);
    },
    moveHorizontal(dir) {
      const entries = this.visibleEntries();
      const cur = this.currentEntry();
      if (!cur || cur.depth == null) return;
      const g = this.$refs[this.groupRef(cur.group)];
      if (!g) return;
      if (dir > 0) {
        if (cur.kind !== "dir") return;
        if (g.isDirCollapsed(cur.path)) {
          g.setDirOpen(cur.path, true);
          return;
        }
        const curIdx = entries.findIndex((en) => en.key === cur.key);
        const next = entries[curIdx + 1];
        if (next && next.depth > cur.depth) this.applyCursor(next);
        return;
      }
      if (cur.kind === "dir" && !g.isDirCollapsed(cur.path)) {
        g.setDirOpen(cur.path, false);
        return;
      }
      this.cursorToParent(entries, cur);
    },
    showExcludeTip(e) {
      const r = e.currentTarget.getBoundingClientRect();
      this.tip = { text: this.excludeTip, x: Math.max(6, Math.min(r.left, window.innerWidth - 390)), y: r.bottom + 6 };
    },
    onGlobalKey(e) {
      if (this.store.excludePrompt) return;
      if (e.key === "Escape") {
        this.tip = null;
        this.menu = null;
        this.rowMenu = null;
        if (this.store.busy) return;
        this.confirmUndo = false;
        this.confirmFile = null;
        return;
      }
      if (document.activeElement !== this.$el || this.menu || this.rowMenu) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        this.moveSel(e.key === "ArrowDown" ? 1 : -1);
      } else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        this.moveHorizontal(e.key === "ArrowRight" ? 1 : -1);
      } else if (e.key === " ") {
        e.preventDefault();
        this.toggleSelected();
      }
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
    async askUndo() {
      if (this.store.busy) return;
      this.rowMenu = null;
      const info = await getPushedInfo();
      if (info && info.pushed) {
        // 已推送到远端：提醒“仅本地撤销”的影响，并把回滚并推送作为推荐路径
        this.store.rewritePrompt = {
          kind: "undo",
          ...info,
          confirm: async () => { await this.performUndo(true); },
          safe: async () => { await this.revertAndPush(info.hash); },
        };
        return;
      }
      this.confirmUndo = true;
    },
    async undoLast() {
      await this.performUndo(false);
    },
    async performUndo(fromPushed) {
      if (this.store.busy) return;
      this.confirmUndo = false;
      this.store.busy = true;
      try {
        const hash = await undoLastCommit();
        this.toast("已在本地撤销提交 " + hash + "，改动保留在暂存区" + (fromPushed ? "；远端仍保留该提交" : ""));
      } catch (e) {
        if (fromPushed) throw e; // 由提醒弹窗统一提示
        this.toast(String(e));
      } finally { this.store.busy = false; }
    },
    async revertAndPush(hash) {
      if (this.store.busy) return;
      this.store.busy = true;
      let short = "";
      try {
        short = await revertCommit(hash);
      } catch (e) {
        this.store.busy = false;
        throw e; // 由提醒弹窗统一提示
      }
      try {
        this.store.netOp = "push";
        const res = await doPush(false);
        if (res && res.needsAuth) { this.toast("已创建回滚提交 " + short + "，推送需要登录"); return; }
        if (res && res.ok) { this.toast("已创建回滚提交 " + short + " 并推送"); return; }
        if (res && res.code === "rejected") {
          this.toast("已创建回滚提交 " + short + "，但远端有新提交，请先同步再推送");
          await showSyncPrompt("rejected", { autoPush: true });
          return;
        }
        this.toast("已创建回滚提交 " + short + "，但推送失败：" + ((res && res.message) || "未知错误"));
      } catch (e) {
        this.toast("已创建回滚提交 " + short + "，但推送失败：" + e);
      } finally { this.store.busy = false; this.store.netOp = null; }
    },
    async commitAndPush() {
      if (!this.store.repo || !this.store.repo.has_remote) { this.toast("当前仓库未配置远端，无法提交并推送"); return; }
      if (!this.message.trim()) { this.toast("请先填写提交信息"); return; }
      if (!this.stagedRows.length) { this.toast("暂存区为空，请先暂存文件"); return; }
      this.store.busy = true;
      let hash = "";
      try {
        hash = await doCommit(this.message.trim(), this.amend);
        this.message = "";
        this.amend = false;
        this.store.netOp = "push";
        const res = await doPush(false);
        if (res && res.needsAuth) {
          this.toast("已提交 " + hash + "，推送需要登录");
          return;
        }
        if (res && res.ok) {
          this.toast("已提交并推送 " + hash);
          return;
        }
        if (res && res.code === "rejected") {
          this.toast("已提交 " + hash + "，但远端有新提交，请先同步再推送");
          await showSyncPrompt("rejected", { autoPush: true });
          return;
        }
        this.toast("已提交 " + hash + "，但推送失败：" + ((res && res.message) || "未知错误"));
      } catch (e) {
        this.toast(hash ? "已提交 " + hash + "，但推送失败：" + e : String(e));
      } finally { this.store.busy = false; this.store.netOp = null; }
    },
  },
};
</script>

<style scoped>
.tip-bubble.multi { white-space: pre-line; max-width: 380px; line-height: 1.55; overflow-wrap: anywhere; }
</style>
