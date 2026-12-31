<template>
  <div class="diff">
    <template v-if="curPath">
      <div class="diff-head" @dblclick="onHeadDblClick">
        <span class="path"><span style="color:var(--text-3)">{{ splitPath(curPath).dir }}</span><b>{{ splitPath(curPath).name }}</b></span>
        <span class="stats"><span class="plus">+{{ stats.plus }}</span> <span class="minus">−{{ stats.minus }}</span></span>
        <span class="acts">
          <button class="diff-max-btn" :class="{ on: maximized }" :data-tip="maximized ? '还原 diff 面板' : '最大化 diff 面板'" aria-label="最大化/还原" @mousedown.stop @dblclick.stop @click.stop="$emit('toggle-maximize')">
            <svg v-if="maximized" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="4 14 10 14 10 20" /><polyline points="20 10 14 10 14 4" /><line x1="14" y1="10" x2="21" y2="3" /><line x1="3" y1="21" x2="10" y2="14" /></svg>
            <svg v-else width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="15 3 21 3 21 9" /><polyline points="9 21 3 21 3 15" /><line x1="21" y1="3" x2="14" y2="10" /><line x1="3" y1="21" x2="10" y2="14" /></svg>
          </button>
          <button v-if="menuItems.length" class="diff-more" :class="{ on: !!menu }" aria-label="操作" @mousedown.stop @click.stop="toggleMenu">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg>
          </button>
        </span>
      </div>
      <div class="diff-bar" @dblclick="onHeadDblClick">
        <template v-if="diffBlocks.length">
          <button class="dlink" :disabled="diffAt === 0" title="跳到上一个改动块" @click="jumpDiff(-1)">↑ 上一差异</button>
          <button class="dlink" :disabled="diffAt === diffBlocks.length - 1" title="跳到下一个改动块" @click="jumpDiff(1)">↓ 下一差异</button>
          <span class="diff-pos">{{ diffAt < 0 ? `共 ${diffBlocks.length} 处` : `${diffAt + 1}/${diffBlocks.length}` }}</span>
        </template>
        <button class="dlink" title="用 VS Code 并排打开这两个版本" @click="compareWith('vscode')">VSCode 对比</button>
        <button class="dlink" title="用 Beyond Compare 并排打开这两个版本" @click="compareWith('bcompare')">BCompare 对比</button>
        <label v-if="splitView" class="full-ctx" data-tip="左右对比时过长的代码行自动折行显示">
          <input type="checkbox" :checked="wrap" @change="toggleWrap($event.target.checked)" />
          <span>自动换行</span>
        </label>
        <label class="full-ctx" data-tip="显示整个文件的全部行（全文），不只看改动附近">
          <input type="checkbox" :checked="diffContext === 'all'" @change="toggleFullContext($event.target.checked)" />
          <span>全文</span>
        </label>
      </div>
      <div v-if="confirm" class="diff-confirm">
        <span>{{ confirm.text }}</span>
        <button class="btn" @click="confirm = null">取消</button>
        <button class="btn danger" :disabled="store.busy" @click="runConfirm">{{ confirm.okLabel }}</button>
      </div>
      <div class="diff-body-wrap" v-if="lines.length">
        <div class="diff-body" :class="{ 'split-drag': !!splitDrag, 'has-hscroll': splitView && !wrap && (hMax[0] > 0 || hMax[1] > 0) }" @scroll="menu = null" @wheel="onDiffWheel">
          <div v-if="splitView" class="diff-inner split" :class="{ nowrap: !wrap }" :style="splitStyle">
            <div class="split-handle" :class="{ active: !!splitDrag }" :style="{ left: splitPct + '%' }" @pointerdown.prevent="startSplitDrag"></div>
            <template v-for="(r, ri) in splitRows" :key="ri">
              <div v-if="r.type === 'hunk'" class="dline hunk" :class="{ jump: jumpRow(r) }" :data-row="r.idxs[0]">
                <span class="code" v-html="r.line.html"></span>
                <span v-if="canActOnDiff" class="hunk-acts">
                  <template v-if="commitMode">
                    <button class="hunk-act danger" :disabled="store.busy" @click="askCommitRollbackHunk(r.line.code)">回滚区块</button>
                  </template>
                  <template v-else-if="store.selectedStaged">
                    <button class="hunk-act" :disabled="store.busy" @click="doUnstageHunk(r.line.code)">取消暂存区块</button>
                    <button class="hunk-act danger" :disabled="store.busy" @click="askDiscardHunk(r.line.code)">放弃区块</button>
                  </template>
                  <template v-else>
                    <button class="hunk-act" :disabled="store.busy" @click="doStageHunk(r.line.code)">暂存区块</button>
                    <button class="hunk-act danger" :disabled="store.busy" @click="askDiscardHunk(r.line.code)">放弃区块</button>
                  </template>
                </span>
              </div>
              <div v-else class="srow" :class="{ jump: jumpRow(r) }" :data-row="r.idxs[0]">
                <div class="scell" :class="r.left ? r.left.type : 'empty'">
                  <span class="ln">{{ r.left ? r.left.oldLn : "" }}</span><span class="code" v-if="r.left" v-html="r.left.sideHtml"></span>
                </div>
                <div class="scell" :class="r.right ? r.right.type : 'empty'">
                  <span class="ln">{{ r.right ? r.right.newLn : "" }}</span><span class="code" v-if="r.right" v-html="r.right.sideHtml"></span>
                </div>
              </div>
            </template>
          </div>
          <div v-else class="diff-inner">
            <div v-for="(l, i) in lines" :key="i" class="dline" :class="[l.type, { jump: diffBlocks.length > 1 && inJump(i) }]" :data-row="i">
              <span class="ln">{{ l.ln }}</span><span class="code" v-html="l.html"></span>
              <span v-if="l.type === 'hunk' && canActOnDiff" class="hunk-acts">
                <template v-if="commitMode">
                  <button class="hunk-act danger" :disabled="store.busy" @click="askCommitRollbackHunk(l.code)">回滚区块</button>
                </template>
                <template v-else-if="store.selectedStaged">
                  <button class="hunk-act" :disabled="store.busy" @click="doUnstageHunk(l.code)">取消暂存区块</button>
                  <button class="hunk-act danger" :disabled="store.busy" @click="askDiscardHunk(l.code)">放弃区块</button>
                </template>
                <template v-else>
                  <button class="hunk-act" :disabled="store.busy" @click="doStageHunk(l.code)">暂存区块</button>
                  <button class="hunk-act danger" :disabled="store.busy" @click="askDiscardHunk(l.code)">放弃区块</button>
                </template>
              </span>
            </div>
          </div>
        </div>
        <div v-if="splitView && !wrap && (hMax[0] > 0 || hMax[1] > 0)" class="diff-hscrolls" :style="splitStyle">
          <div v-for="s in [0, 1]" :key="s" class="diff-hscroll" @mousedown.self.prevent="startHScrollTrack(s, $event)">
            <div v-if="hMax[s] > 0" class="hscroll-thumb" :class="{ active: hDrag && hDrag.side === s }" :style="{ width: hThumbW(s) + 'px', transform: 'translateX(' + hThumbX(s) + 'px)' }" @mousedown.prevent="startHScrollDrag(s, $event)"></div>
          </div>
        </div>
      </div>
      <div class="empty" v-else>{{ stashMode ? "该文件在此贮藏中无法生成差异" : commitMode ? "该文件在此提交中无差异" : "无差异（可能是新增文件或已暂存）" }}</div>
    </template>
    <div class="empty" v-else>{{ stashMode ? "选择左侧文件查看该贮藏的差异" : commitMode ? "选择左侧文件查看该提交的差异" : "选择一个文件查看差异" }}</div>
    <div v-if="menu" class="ctx-menu diff-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <template v-for="(it, i) in menuItems" :key="i">
        <div v-if="it.sep" class="ctx-sep"></div>
        <div v-else-if="it.header" class="ctx-head">{{ it.header }}</div>
        <div v-else-if="it.check" class="ctx-check" @click="runMenuItem(it)">
          <svg class="tick" :class="{ on: it.checked }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ it.label }}
        </div>
        <div v-else class="ctx-item" :class="{ danger: it.danger, disabled: it.disabled }" @click="runMenuItem(it)">{{ it.label }}</div>
      </template>
    </div>
  </div>
</template>

<script>
import {
  store, stage, unstage, selectFile, selectCommitFile, selectStashFile,
  discardFile, stageHunk, unstageHunk, discardHunk,
  rollbackCommitFile, rollbackCommitHunk, selectedCommitInfo, compareFile,
} from "../store.js";
import { renderDiff, diffStats, splitPath } from "../gitutil.js";

const CONTEXT_OPTIONS = [
  { value: "1", label: "1" },
  { value: "3", label: "3" },
  { value: "6", label: "6" },
  { value: "12", label: "12" },
  { value: "25", label: "25" },
  { value: "50", label: "50" },
  { value: "100", label: "100" },
  { value: "all", label: "显示全文" },
];
const CONTEXT_VALUES = CONTEXT_OPTIONS.map((o) => o.value);

function readDiffContext() {
  try {
    const v = localStorage.getItem("gitdesk.diffContext");
    return CONTEXT_VALUES.includes(v) ? v : "3";
  } catch { return "3"; }
}

function errText(e) {
  return typeof e === "string" ? e : (e && e.message) || String(e);
}

const SPLIT_MIN_WIDTH = 900;
const SPLIT_MIN_PCT = 20;
const SPLIT_MAX_PCT = 80;
const SPLIT_PCT_KEY = "gitdesk.splitPct";

function readSplitPct() {
  try {
    const v = Number(localStorage.getItem(SPLIT_PCT_KEY));
    if (Number.isFinite(v) && v >= SPLIT_MIN_PCT && v <= SPLIT_MAX_PCT) return v;
  } catch { /* ignore */ }
  return 50;
}

const WRAP_KEY = "gitdesk.diffWrap";

function readWrap() {
  try {
    const v = localStorage.getItem(WRAP_KEY);
    if (v === "0") return false;
    if (v === "1") return true;
  } catch { /* ignore */ }
  return true;
}

export default {
  name: "DiffPane",
  inject: ["toast"],
  props: { maximized: { type: Boolean, default: false } },
  emits: ["toggle-maximize"],
  data() {
    const ctx = readDiffContext();
    return {
      store, confirm: null, menu: null, diffContext: ctx, lastContext: ctx === "all" ? "3" : ctx,
      diffAt: -1, pendingJump: false, paneW: 0, splitPct: readSplitPct(), splitDrag: null, wrap: readWrap(), hMax: [0, 0], hView: [0, 0], hTrack: [0, 0], hPos: [0, 0], hDrag: null,
    };
  },
  computed: {
    splitView() { return this.paneW >= SPLIT_MIN_WIDTH; },
    splitRows() {
      const rows = [];
      const lines = this.lines;
      for (let i = 0; i < lines.length;) {
        const l = lines[i];
        if (l.type === "hunk") { rows.push({ type: "hunk", line: l, idxs: [i] }); i++; continue; }
        if (l.type === "ctx") { rows.push({ type: "row", left: l, right: l, idxs: [i] }); i++; continue; }
        let j = i;
        while (j < lines.length && (lines[j].type === "add" || lines[j].type === "del")) j++;
        const dels = [], adds = [];
        for (let k = i; k < j; k++) (lines[k].type === "del" ? dels : adds).push({ line: lines[k], idx: k });
        const n = Math.max(dels.length, adds.length);
        for (let k = 0; k < n; k++) {
          const d = dels[k] || null, a = adds[k] || null;
          rows.push({ type: "row", left: d ? d.line : null, right: a ? a.line : null, idxs: [d && d.idx, a && a.idx].filter((x) => x != null) });
        }
        i = j;
      }
      return rows;
    },
    splitStyle() {
      return { "--split-pct": this.splitPct + "%", "--sl": this.hPos[0] + "px", "--sr": this.hPos[1] + "px" };
    },
    commitMode() { return !!this.store.selectedCommit; },
    stashMode() { return !this.commitMode && !!this.store.selectedStash; },
    curPath() { return this.commitMode ? this.store.commitPath : this.stashMode ? this.store.stashPath : this.store.selectedPath; },
    curDiff() { return this.commitMode ? this.store.commitDiff : this.stashMode ? this.store.stashDiff : this.store.diff; },
    lines() { return renderDiff(this.curDiff, this.curPath); },
    diffBlocks() {
      const blocks = [];
      let start = -1;
      this.lines.forEach((l, i) => {
        const changed = l.type === "add" || l.type === "del";
        if (changed) { if (start < 0) start = i; }
        else if (start >= 0) { blocks.push([start, i - 1]); start = -1; }
      });
      if (start >= 0) blocks.push([start, this.lines.length - 1]);
      return blocks;
    },
    stats() { return diffStats(this.curDiff); },
    canActOnDiff() { return this.stashMode ? false : this.commitMode ? !!this.store.commitPath : !!this.store.selectedPath; },
    contextMenuItems() {
      return [
        { header: "上下文行数" },
        ...CONTEXT_OPTIONS.map((o) => ({
          label: o.label,
          check: true,
          checked: this.diffContext === o.value,
          act: () => this.setContext(o.value),
        })),
      ];
    },
    menuItems() {
      let acts = [];
      if (this.commitMode) {
        if (this.store.commitPath && this.lines.length) acts = [{ label: "回滚文件…", danger: true, act: () => this.askCommitRollbackFile() }];
      } else if (!this.stashMode && this.store.selectedPath) {
        if (this.store.selectedStaged) {
          acts = [
            { label: "取消暂存文件", act: () => this.unstageThis() },
            { label: "放弃文件…", danger: true, disabled: !this.lines.length, act: () => this.askDiscardFile() },
          ];
        } else {
          acts = [
            { label: "暂存文件", act: () => this.stageThis() },
            { label: "放弃文件…", danger: true, disabled: !this.lines.length, act: () => this.askDiscardFile() },
          ];
        }
      }
      return acts.length ? [...acts, { sep: true }, ...this.contextMenuItems] : this.contextMenuItems;
    },
  },
  watch: {
    "store.selectedPath"() { this.resetState(); },
    "store.selectedCommit"() { this.resetState(); },
    "store.selectedStaged"() { this.resetState(); },
    "store.commitPath"() { this.resetState(); },
    "store.selectedStash"() { this.resetState(); },
    "store.stashPath"() { this.resetState(); },
    curDiff() {
      this.diffAt = -1;
      if (!this.pendingJump) return;
      this.pendingJump = false;
      if (!this.diffBlocks.length) return;
      this.diffAt = 0;
      this.$nextTick(() => this.scrollToActiveBlock());
    },
    maximized() {
      const a = this.captureScrollAnchor();
      this.$nextTick(() => requestAnimationFrame(() => requestAnimationFrame(() => this.restoreScrollAnchor(a))));
      this.$nextTick(() => requestAnimationFrame(() => this.measureHScroll()));
    },
    splitView() { this.$nextTick(() => this.measureHScroll()); },
    wrap() {
      const a = this.captureScrollAnchor();
      this.hPos = [0, 0];
      this.$nextTick(() => requestAnimationFrame(() => requestAnimationFrame(() => {
        this.restoreScrollAnchor(a);
        this.measureHScroll();
      })));
    },
    splitPct() { this.$nextTick(() => requestAnimationFrame(() => this.measureHScroll())); },
    lines() { this.$nextTick(() => this.measureHScroll()); },
  },
  mounted() {
    window.addEventListener("mousedown", this.onDocDown);
    window.addEventListener("keydown", this.onDocKey);
    window.addEventListener("pointermove", this.onSplitMove);
    window.addEventListener("pointerup", this.onSplitEnd);
    window.addEventListener("pointercancel", this.onSplitEnd);
    this.paneW = this.$el.clientWidth || 0;
    if (window.ResizeObserver) {
      this.ro = new ResizeObserver((entries) => {
        const w = entries[0] && entries[0].contentRect ? entries[0].contentRect.width : 0;
        if (Math.abs(w - this.paneW) > 0.5) {
          this.paneW = w;
          this.$nextTick(() => requestAnimationFrame(() => this.measureHScroll()));
        }
      });
      this.ro.observe(this.$el);
    }
  },
  beforeUnmount() {
    window.removeEventListener("mousedown", this.onDocDown);
    window.removeEventListener("keydown", this.onDocKey);
    window.removeEventListener("pointermove", this.onSplitMove);
    window.removeEventListener("pointerup", this.onSplitEnd);
    window.removeEventListener("pointercancel", this.onSplitEnd);
    if (this.ro) this.ro.disconnect();
  },
  methods: {
    hThumbW(s) {
      const max = this.hMax[s], view = this.hView[s], track = this.hTrack[s];
      if (max <= 0 || !view || !track) return 0;
      return Math.max(36, Math.round((track * view) / (view + max)));
    },
    hThumbX(s) {
      const max = this.hMax[s];
      if (max <= 0) return 0;
      const range = Math.max(1, this.hTrack[s] - this.hThumbW(s));
      return Math.round((this.hPos[s] / max) * range);
    },
    setHScroll(s, left) {
      const v = Math.max(0, Math.min(this.hMax[s], left));
      const a = Math.min(v, this.hMax[0]);
      const b = Math.min(v, this.hMax[1]);
      if (this.hPos[0] === a && this.hPos[1] === b) return;
      this.hPos = [a, b];
    },
    measureHScroll() {
      if (!this.splitView || this.wrap) {
        this.hMax = [0, 0]; this.hPos = [0, 0]; this.hView = [0, 0]; this.hTrack = [0, 0];
        return;
      }
      const max = [0, 0], view = [0, 0], track = [0, 0];
      const row = this.$el.querySelector(".srow");
      const cells = row ? row.querySelectorAll(".scell") : [];
      for (let s = 0; s < 2; s++) {
        if (!cells[s]) continue;
        track[s] = cells[s].getBoundingClientRect().width;
        const c = cells[s].querySelector(".code");
        if (c) view[s] = c.clientWidth;
      }
      for (const code of this.$el.querySelectorAll(".srow .code")) {
        const cell = code.closest(".scell");
        const s = cell && cell.parentElement.firstElementChild === cell ? 0 : 1;
        max[s] = Math.max(max[s], code.scrollWidth - code.clientWidth);
      }
      this.hMax = max; this.hView = view; this.hTrack = track;
      const pos = this.hPos.map((p, s) => Math.min(p, max[s]));
      if (pos[0] !== this.hPos[0] || pos[1] !== this.hPos[1]) this.hPos = pos;
    },
    onDiffWheel(e) {
      if (!this.splitView || this.wrap || (this.hMax[0] <= 0 && this.hMax[1] <= 0)) return;
      const cell = e.target.closest && e.target.closest(".scell");
      if (!cell) return;
      const s = cell.parentElement.firstElementChild === cell ? 0 : 1;
      if (this.hMax[s] <= 0) return;
      const dx = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.shiftKey ? e.deltaY : 0;
      if (!dx) return;
      e.preventDefault();
      this.setHScroll(s, this.hPos[s] + dx);
    },
    startHScrollTrack(s, e) {
      if (e.button !== 0 || this.hMax[s] <= 0) return;
      const rect = e.currentTarget.getBoundingClientRect();
      const range = Math.max(1, this.hTrack[s] - this.hThumbW(s));
      this.setHScroll(s, ((e.clientX - rect.left - this.hThumbW(s) / 2) / range) * this.hMax[s]);
    },
    startHScrollDrag(s, e) {
      if (e.button !== 0) return;
      const sel = window.getSelection && window.getSelection();
      if (sel) sel.removeAllRanges();
      this.hDrag = { side: s, x: e.clientX, pos: this.hPos[s], range: Math.max(1, this.hTrack[s] - this.hThumbW(s)) };
    },
    splitPath,
    startSplitDrag(e) {
      if (e.button !== 0) return;
      const inner = this.$el.querySelector(".diff-inner.split");
      if (!inner) return;
      const sel = window.getSelection && window.getSelection();
      if (sel) sel.removeAllRanges();
      this.splitDrag = { x: e.clientX, pct: this.splitPct, w: inner.getBoundingClientRect().width || 1 };
      if (e.currentTarget.setPointerCapture) {
        try { e.currentTarget.setPointerCapture(e.pointerId); } catch { /* ignore */ }
      }
    },
    onSplitMove(e) {
      const d = this.splitDrag;
      if (d) {
        const pct = d.pct + ((e.clientX - d.x) / d.w) * 100;
        this.splitPct = Math.round(Math.min(SPLIT_MAX_PCT, Math.max(SPLIT_MIN_PCT, pct)) * 10) / 10;
      }
      const h = this.hDrag;
      if (h) this.setHScroll(h.side, h.pos + ((e.clientX - h.x) / h.range) * this.hMax[h.side]);
    },
    onSplitEnd() {
      if (this.splitDrag) {
        this.splitDrag = null;
        try { localStorage.setItem(SPLIT_PCT_KEY, String(this.splitPct)); } catch { /* ignore */ }
      }
      if (this.hDrag) this.hDrag = null;
    },
    onHeadDblClick(e) {
      if (e.target.closest("button, label, input, a, .path, .stats")) return;
      this.$emit("toggle-maximize");
    },
    resetState() { this.confirm = null; this.menu = null; this.diffAt = -1; this.pendingJump = true; },
    onDocDown(e) {
      const t = e.target;
      if (this.menu && !(t.closest && (t.closest(".diff-menu") || t.closest(".diff-more")))) this.menu = null;
    },
    onDocKey(e) {
      if (e.key !== "Escape") return;
      if (this.menu) this.menu = null;
      else if (this.confirm) this.confirm = null;
      else if (this.maximized) this.$emit("toggle-maximize");
    },
    toggleMenu(e) {
      if (this.menu) { this.menu = null; return; }
      const r = e.currentTarget.getBoundingClientRect();
      const h = this.menuItems.reduce((n, it) => n + (it.sep ? 9 : it.header ? 25 : 30), 0) + 12;
      const w = 176;
      const x = Math.max(6, Math.min(r.left, window.innerWidth - w - 8));
      let y = r.bottom + 4;
      if (y + h > window.innerHeight - 8) y = Math.max(6, r.top - h - 4);
      this.menu = { x, y };
    },
    runMenuItem(it) {
      if (it.disabled) return;
      this.menu = null;
      it.act();
    },
    setContext(v) {
      try { localStorage.setItem("gitdesk.diffContext", v); } catch { /* ignore */ }
      this.diffContext = v;
      if (v !== "all") this.lastContext = v;
      this.pendingJump = true;
      this.reloadDiff();
    },
    toggleFullContext(on) {
      this.setContext(on ? "all" : this.lastContext);
    },
    toggleWrap(on) {
      this.wrap = on;
      try { localStorage.setItem(WRAP_KEY, on ? "1" : "0"); } catch { /* ignore */ }
    },
    async reloadDiff() {
      if (this.commitMode) {
        if (this.store.commitPath) await selectCommitFile(this.store.commitPath);
      } else if (this.stashMode) {
        if (this.store.stashPath) await selectStashFile(this.store.stashPath);
      } else if (this.store.selectedPath) {
        await selectFile(this.store.selectedPath, this.store.selectedStaged);
      }
    },
    inJump(i) {
      if (this.diffAt < 0) return false;
      const b = this.diffBlocks[this.diffAt];
      return !!b && i >= b[0] && i <= b[1];
    },
    jumpRow(r) {
      if (this.diffBlocks.length <= 1 || this.diffAt < 0) return false;
      const b = this.diffBlocks[this.diffAt];
      return !!b && r.idxs.some((i) => i >= b[0] && i <= b[1]);
    },
    jumpDiff(dir) {
      const n = this.diffBlocks.length;
      if (!n) return;
      if (dir > 0) this.diffAt = this.diffAt < 0 ? 0 : Math.min(n - 1, this.diffAt + 1);
      else this.diffAt = this.diffAt < 0 ? n - 1 : Math.max(0, this.diffAt - 1);
      this.$nextTick(() => this.scrollToActiveBlock());
    },
    captureScrollAnchor() {
      const body = this.$el.querySelector(".diff-body");
      if (!body) return null;
      const atBottom = body.scrollTop + body.clientHeight >= body.scrollHeight - 2;
      const bodyTop = body.getBoundingClientRect().top;
      let row = null;
      for (const el of body.querySelectorAll("[data-row]")) {
        const r = el.getBoundingClientRect();
        if (r.bottom > bodyTop + 1) { row = el; break; }
      }
      return {
        atBottom,
        scrollTop: body.scrollTop,
        rowId: row ? row.dataset.row : null,
        offset: row ? row.getBoundingClientRect().top - bodyTop : 0,
      };
    },
    restoreScrollAnchor(a) {
      if (!a) return;
      const body = this.$el.querySelector(".diff-body");
      if (!body) return;
      if (a.atBottom) { body.scrollTop = body.scrollHeight; return; }
      const el = a.rowId != null ? body.querySelector(`[data-row="${a.rowId}"]`) : null;
      if (!el) { body.scrollTop = a.scrollTop; return; }
      const top = el.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop;
      body.scrollTop = Math.max(0, top - a.offset);
    },
    scrollToActiveBlock() {
      if (this.diffAt < 0) return;
      const b = this.diffBlocks[this.diffAt];
      if (!b) return;
      const body = this.$el.querySelector(".diff-body");
      const row = this.$el.querySelector(`.diff-body [data-row="${b[0]}"]`);
      if (!body || !row) return;
      const rect = row.getBoundingClientRect();
      const top = rect.top - body.getBoundingClientRect().top + body.scrollTop;
      const lh = parseFloat(getComputedStyle(body).lineHeight) || 19;
      body.scrollTop = Math.max(0, top - lh * 6);
    },
    async compareWith(target) {
      const path = this.curPath;
      if (!path) return;
      if (this.commitMode) await compareFile(target, { mode: "commit", hash: this.store.selectedCommit, path });
      else if (this.stashMode) await compareFile(target, { mode: "stash", reflog: this.store.selectedStash, path });
      else await compareFile(target, { mode: "work", path, staged: this.store.selectedStaged });
    },
    async stageThis() {
      const path = this.store.selectedPath;
      if (!path) return;
      await stage([path]);
      await this.afterAction(path, false);
    },
    async unstageThis() {
      const path = this.store.selectedPath;
      if (!path) return;
      await unstage([path]);
      await this.afterAction(path, true);
    },
    async doStageHunk(header) {
      const path = this.store.selectedPath;
      if (!path) return;
      this.store.busy = true;
      try {
        await stageHunk(path, header);
        await this.afterAction(path, false);
      } catch (e) { this.toast(errText(e)); }
      finally { this.store.busy = false; }
    },
    async doUnstageHunk(header) {
      const path = this.store.selectedPath;
      if (!path) return;
      this.store.busy = true;
      try {
        await unstageHunk(path, header);
        await this.afterAction(path, true);
      } catch (e) { this.toast(errText(e)); }
      finally { this.store.busy = false; }
    },
    askDiscardFile() {
      const path = this.store.selectedPath;
      if (!path) return;
      const staged = this.store.selectedStaged;
      this.confirm = {
        text: staged
          ? `放弃「${path}」的所有未提交更改？将恢复到上次提交（含已暂存与未暂存），无法撤销。`
          : `放弃「${path}」的未暂存更改？将恢复到暂存区版本，无法撤销。`,
        okLabel: "确认放弃",
        run: async () => {
          await discardFile(path, staged);
          await this.afterAction(path, staged);
          this.toast("已放弃文件");
        },
      };
    },
    askDiscardHunk(header) {
      const path = this.store.selectedPath;
      if (!path) return;
      const staged = this.store.selectedStaged;
      this.confirm = {
        text: staged
          ? "放弃此区块的已暂存更改？将从暂存区和工作区一起撤回，无法撤销。"
          : "放弃此区块？这一区块的未暂存更改将被丢弃，无法撤销。",
        okLabel: "确认放弃",
        run: async () => {
          await discardHunk(path, header, staged);
          await this.afterAction(path, staged);
          this.toast("已放弃区块");
        },
      };
    },
    askCommitRollbackFile() {
      const hash = this.store.selectedCommit;
      const path = this.store.commitPath;
      if (!hash || !path) return;
      const info = selectedCommitInfo();
      const short = info ? info.short : hash.slice(0, 8);
      this.confirm = {
        text: `回滚「${path}」在提交 ${short} 中的改动？将反向应用到工作区（不改写提交历史），若工作区文件已变化可能失败，无法撤销。`,
        okLabel: "确认回滚",
        run: async () => {
          await rollbackCommitFile(hash, path);
          this.toast("已回滚文件");
        },
      };
    },
    askCommitRollbackHunk(header) {
      const hash = this.store.selectedCommit;
      const path = this.store.commitPath;
      if (!hash || !path) return;
      this.confirm = {
        text: "回滚此区块？将把这次提交该区块的改动反向应用到工作区（不改写提交历史），无法撤销。",
        okLabel: "确认回滚",
        run: async () => {
          await rollbackCommitHunk(hash, path, header);
          this.toast("已回滚区块");
        },
      };
    },
    async runConfirm() {
      const c = this.confirm;
      if (!c) return;
      this.confirm = null;
      this.menu = null;
      this.store.busy = true;
      try { await c.run(); }
      catch (e) { this.toast(errText(e)); }
      finally { this.store.busy = false; }
    },
    async afterAction(path, wasStaged) {
      if (this.store.selectedPath !== path) return;
      const e = this.store.entries.find((x) => x.path === path);
      const hasStaged = !!e && e.x !== " " && e.x !== "?";
      const hasWork = !!e && (e.y !== " " || (e.x === "?" && e.y === "?"));
      if (wasStaged) {
        if (hasStaged) await selectFile(path, true);
        else if (hasWork) await selectFile(path, false);
        else { this.store.selectedPath = null; this.store.diff = ""; }
      } else if (hasWork) {
        await selectFile(path, false);
      } else if (hasStaged) {
        await selectFile(path, true);
      } else {
        this.store.selectedPath = null;
        this.store.diff = "";
      }
    },
  },
};
</script>
