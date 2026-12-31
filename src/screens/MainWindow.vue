<template>
  <div class="screen" :class="{ resizing: !!drag, row: drag && drag.kind === 'history', col: drag && drag.kind !== 'history', 'diff-max': diffMax }">
    <AppToolbar @open-clone="$emit('open-clone')" @open-settings="$emit('open-settings')" />
    <div class="merge-bar" v-if="store.repo && store.repo.rebasing">
      <span>⚠ 变基暂停：解决冲突并暂存后，点击「继续变基」</span>
      <span class="grow"></span>
      <button class="btn" @click="openRepoFolder">打开文件夹</button>
      <button class="btn danger" :disabled="store.busy" @click="abortRebaseAction">中止变基</button>
      <button class="btn primary" :disabled="store.busy" @click="continueRebaseAction">继续变基</button>
    </div>
    <div class="merge-bar" v-else-if="store.repo && store.repo.merging">
      <span>⚠ 合并暂停：解决冲突并暂存后，点击「继续合并」</span>
      <span class="grow"></span>
      <button class="btn" @click="openRepoFolder">打开文件夹</button>
      <button class="btn danger" :disabled="store.busy" @click="abort">中止合并</button>
      <button class="btn primary" :disabled="store.busy" @click="continueMergeAction">继续合并</button>
    </div>
    <div class="main" :style="{ '--sidebar-w': layout.sidebar + 'px' }">
      <AppSidebar @open-clone="$emit('open-clone')" />
      <div class="splitter v" :class="{ active: drag && drag.kind === 'sidebar' }" @pointerdown.prevent="startDrag($event, 'sidebar')"></div>
      <div class="content" ref="content" :class="{ 'diff-max': diffMax }">
        <template v-if="store.repo">
          <CommitHistory :style="historyStyle" />
          <div class="splitter h" :class="{ active: drag && drag.kind === 'history' }" @pointerdown.prevent="startDrag($event, 'history')"></div>
          <div class="bottom" ref="bottom" :style="{ '--changes-w': (diffMax ? maxChanges : layout.changes) + 'px' }">
            <CommitChanges v-if="store.selectedCommit" />
            <StashChanges v-else-if="store.selectedStash" />
            <ChangesPanel v-else />
            <div class="splitter v" :class="{ active: drag && drag.kind === 'changes' }" @pointerdown.prevent="startDrag($event, 'changes')"></div>
            <DiffPane :maximized="diffMax" @toggle-maximize="toggleDiffMax" />
          </div>
        </template>
        <div v-else class="empty-state">
          <div class="big">🗂</div>
          <div>尚未打开仓库</div>
          <div class="hint">从左侧选择一个仓库，或</div>
          <div class="empty-actions">
            <button class="btn primary" @click="openPicker">打开仓库</button>
            <button class="btn" @click="$emit('open-clone')">克隆仓库</button>
          </div>
        </div>
      </div>
    </div>
    <StatusBar />
  </div>
</template>

<script>
import { store, abortMerge, addRepoPaths, rebaseContinue, rebaseAbort, mergeContinue, openIn } from "../store.js";
import { pickFolder, confirmDialog } from "../dialog.js";
import AppToolbar from "../components/AppToolbar.vue";
import AppSidebar from "../components/AppSidebar.vue";
import CommitHistory from "../components/CommitHistory.vue";
import ChangesPanel from "../components/ChangesPanel.vue";
import CommitChanges from "../components/CommitChanges.vue";
import StashChanges from "../components/StashChanges.vue";
import DiffPane from "../components/DiffPane.vue";
import StatusBar from "../components/StatusBar.vue";

const LAYOUT_KEY = "gitdesk.layout";
const DEFAULT_LAYOUT = { sidebar: 228, history: null, changes: 340 };
const SIDEBAR_MIN = 160, SIDEBAR_MAX = 460;
const HISTORY_MIN = 180, BOTTOM_MIN = 240;
const CHANGES_MIN = 160, DIFF_MIN = 280;
const MAX_CHANGES_KEY = "gitdesk.maxChanges";
const MAX_CHANGES_DEFAULT = 240;

function readMaxChanges() {
  try {
    const v = Number(localStorage.getItem(MAX_CHANGES_KEY));
    if (Number.isFinite(v) && v > 0) return Math.round(Math.max(CHANGES_MIN, v));
  } catch { /* ignore */ }
  return MAX_CHANGES_DEFAULT;
}

function readLayout() {
  try {
    const v = JSON.parse(localStorage.getItem(LAYOUT_KEY)) || {};
    const n = (x, d) => (typeof x === "number" && isFinite(x) ? x : d);
    return {
      sidebar: n(v.sidebar, DEFAULT_LAYOUT.sidebar),
      history: v.history == null ? null : n(v.history, null),
      changes: n(v.changes, DEFAULT_LAYOUT.changes),
    };
  } catch {
    return { ...DEFAULT_LAYOUT };
  }
}

export default {
  name: "MainWindow",
  components: { AppToolbar, AppSidebar, CommitHistory, ChangesPanel, CommitChanges, StashChanges, DiffPane, StatusBar },
  emits: ["open-clone", "open-settings"],
  inject: ["toast"],
  data() {
    return { store, layout: { ...DEFAULT_LAYOUT }, drag: null, diffMax: false, maxChanges: MAX_CHANGES_DEFAULT };
  },
  computed: {
    historyStyle() {
      return this.layout.history == null ? {} : { flex: "0 0 auto", height: this.layout.history + "px" };
    },
  },
  watch: {
    "store.repo.path"(repoPath) {
      this.diffMax = false;
      if (repoPath) this.$nextTick(() => this.clampLayout());
    },
  },
  mounted() {
    this.layout = readLayout();
    this.maxChanges = readMaxChanges();
    this.clampLayout();
    window.addEventListener("pointermove", this.onDragMove);
    window.addEventListener("pointerup", this.onDragEnd);
    window.addEventListener("pointercancel", this.onDragEnd);
    window.addEventListener("resize", this.onWindowResize);
  },
  beforeUnmount() {
    window.removeEventListener("pointermove", this.onDragMove);
    window.removeEventListener("pointerup", this.onDragEnd);
    window.removeEventListener("pointercancel", this.onDragEnd);
    window.removeEventListener("resize", this.onWindowResize);
  },
  methods: {
    clamp(kind, value) {
      if (kind === "sidebar") return Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, value)));
      if (kind === "changes") {
        const w = this.$refs.bottom ? this.$refs.bottom.clientWidth : 0;
        const max = w ? Math.max(CHANGES_MIN, w - DIFF_MIN) : Infinity;
        return Math.round(Math.min(max, Math.max(CHANGES_MIN, value)));
      }
      const h = this.$refs.content ? this.$refs.content.clientHeight : 0;
      const max = h ? Math.max(HISTORY_MIN, h - BOTTOM_MIN) : Infinity;
      return Math.round(Math.min(max, Math.max(HISTORY_MIN, value)));
    },
    clampLayout() {
      const before = JSON.stringify(this.layout);
      this.layout.sidebar = this.clamp("sidebar", this.layout.sidebar);
      this.layout.changes = this.clamp("changes", this.layout.changes);
      if (this.layout.history != null) this.layout.history = this.clamp("history", this.layout.history);
      if (JSON.stringify(this.layout) !== before) this.saveLayout();
      const mc = this.clamp("changes", this.maxChanges);
      if (mc !== this.maxChanges) { this.maxChanges = mc; this.saveMaxChanges(); }
    },
    toggleDiffMax() { this.diffMax = !this.diffMax; },
    saveLayout() {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(this.layout));
    },
    saveMaxChanges() {
      try { localStorage.setItem(MAX_CHANGES_KEY, String(this.maxChanges)); } catch { /* ignore */ }
    },
    setChangesWidth(v) {
      const w = this.clamp("changes", v);
      if (this.diffMax) this.maxChanges = w;
      else this.layout.changes = w;
    },
    startDrag(e, kind) {
      if (e.button !== 0) return;
      const sel = window.getSelection && window.getSelection();
      if (sel) sel.removeAllRanges();
      const el = kind === "sidebar"
        ? this.$el.querySelector(".sidebar")
        : kind === "changes"
          ? this.$refs.bottom.querySelector(".changes")
          : this.$refs.content.querySelector(".history");
      if (!el) return;
      const r = el.getBoundingClientRect();
      this.drag = { kind, x: e.clientX, y: e.clientY, start: kind === "history" ? r.height : r.width };
      if (e.currentTarget.setPointerCapture) e.currentTarget.setPointerCapture(e.pointerId);
    },
    onDragMove(e) {
      const d = this.drag;
      if (!d) return;
      if (d.kind === "sidebar") this.layout.sidebar = this.clamp("sidebar", d.start + e.clientX - d.x);
      else if (d.kind === "changes") {
        this.setChangesWidth(d.start + e.clientX - d.x);
        if (this.diffMax) this.saveMaxChanges();
      } else this.layout.history = this.clamp("history", d.start + e.clientY - d.y);
    },
    onDragEnd() {
      if (!this.drag) return;
      const kind = this.drag.kind;
      this.drag = null;
      if (kind === "changes" && this.diffMax) this.saveMaxChanges();
      else this.saveLayout();
    },
    onWindowResize() {
      this.clampLayout();
    },
    async openPicker() {
      const dir = await pickFolder("选择 Git 仓库文件夹");
      if (dir) await addRepoPaths([dir]);
    },
    async abort() {
      if (this.store.busy) return;
      const ok = await confirmDialog("中止合并将丢弃本次冲突解决进度，工作区回到合并前状态。确定中止？");
      if (!ok) return;
      this.store.busy = true;
      try { await abortMerge(); this.toast("已中止合并，工作区已恢复"); }
      catch (e) { this.toast(String(e)); }
      finally { this.store.busy = false; }
    },
    async abortRebaseAction() {
      if (this.store.busy) return;
      const ok = await confirmDialog("中止变基将丢弃本次同步中的冲突解决进度，并恢复到变基前的状态。确定中止？");
      if (!ok) return;
      this.store.busy = true;
      try {
        const res = await rebaseAbort();
        this.toast(res && res.ok ? "已中止变基，工作区已恢复" : (res && res.message) || "中止变基失败");
      } catch (e) { this.toast(String(e)); }
      finally { this.store.busy = false; }
    },
    async continueRebaseAction() {
      if (this.store.busy) return;
      this.store.busy = true;
      try {
        const res = await rebaseContinue();
        if (res && res.ok) this.toast("变基完成，请继续推送或同步");
        else this.toast((res && res.message) || "继续变基失败");
      } catch (e) { this.toast(String(e)); }
      finally { this.store.busy = false; }
    },
    async continueMergeAction() {
      if (this.store.busy) return;
      this.store.busy = true;
      try {
        const res = await mergeContinue();
        if (res && res.ok) this.toast("合并完成，请继续推送或同步");
        else this.toast((res && res.message) || "继续合并失败");
      } catch (e) { this.toast(String(e)); }
      finally { this.store.busy = false; }
    },
    async openRepoFolder() {
      if (this.store.repo) await openIn("folder", this.store.repo.path);
    },
  },
};
</script>