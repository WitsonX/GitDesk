<template>
  <div class="diff">
    <template v-if="curPath">
      <div class="diff-head">
        <span class="path"><span style="color:var(--text-3)">{{ splitPath(curPath).dir }}</span><b>{{ splitPath(curPath).name }}</b></span>
        <span class="stats"><span class="plus">+{{ stats.plus }}</span> <span class="minus">−{{ stats.minus }}</span></span>
        <span class="acts">
          <button v-if="menuItems.length" class="diff-more" :class="{ on: !!menu }" aria-label="操作" @mousedown.stop @click.stop="toggleMenu">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg>
          </button>
        </span>
      </div>
      <div v-if="confirm" class="diff-confirm">
        <span>{{ confirm.text }}</span>
        <button class="btn" @click="confirm = null">取消</button>
        <button class="btn danger" :disabled="store.busy" @click="runConfirm">{{ confirm.okLabel }}</button>
      </div>
      <div class="diff-body-wrap" v-if="lines.length">
        <div class="diff-body" @scroll="menu = null">
          <div class="diff-inner">
            <div v-for="(l, i) in lines" :key="i" class="dline" :class="l.type">
              <span class="ln">{{ l.ln }}</span><span class="code">{{ l.code }}</span>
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
      </div>
      <div class="empty" v-else>{{ stashMode ? "该文件在此贮藏中无法生成差异" : commitMode ? "该文件在此提交中无差异" : "无差异（可能是新增文件或已暂存）" }}</div>
    </template>
    <div class="empty" v-else>{{ stashMode ? "选择左侧文件查看该贮藏的差异" : commitMode ? "选择左侧文件查看该提交的差异" : "选择一个文件查看差异" }}</div>
    <div v-if="menu" class="ctx-menu diff-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop>
      <div v-for="(it, i) in menuItems" :key="i" class="ctx-item" :class="{ danger: it.danger, disabled: it.disabled }" @click="runMenuItem(it)">{{ it.label }}</div>
    </div>
  </div>
</template>

<script>
import {
  store, stage, unstage, selectFile,
  discardFile, stageHunk, unstageHunk, discardHunk,
  rollbackCommitFile, rollbackCommitHunk, selectedCommitInfo,
} from "../store.js";
import { parseDiff, diffStats, splitPath } from "../gitutil.js";

function errText(e) {
  return typeof e === "string" ? e : (e && e.message) || String(e);
}

export default {
  name: "DiffPane",
  inject: ["toast"],
  data() {
    return { store, confirm: null, menu: null };
  },
  computed: {
    commitMode() { return !!this.store.selectedCommit; },
    stashMode() { return !this.commitMode && !!this.store.selectedStash; },
    curPath() { return this.commitMode ? this.store.commitPath : this.stashMode ? this.store.stashPath : this.store.selectedPath; },
    curDiff() { return this.commitMode ? this.store.commitDiff : this.stashMode ? this.store.stashDiff : this.store.diff; },
    lines() { return parseDiff(this.curDiff); },
    stats() { return diffStats(this.curDiff); },
    canActOnDiff() { return this.stashMode ? false : this.commitMode ? !!this.store.commitPath : !!this.store.selectedPath; },
    menuItems() {
      if (this.stashMode) return [];
      if (this.commitMode) {
        return this.store.commitPath && this.lines.length
          ? [{ label: "回滚文件…", danger: true, act: () => this.askCommitRollbackFile() }]
          : [];
      }
      if (!this.store.selectedPath) return [];
      if (this.store.selectedStaged) {
        return [
          { label: "取消暂存文件", act: () => this.unstageThis() },
          { label: "放弃文件…", danger: true, disabled: !this.lines.length, act: () => this.askDiscardFile() },
        ];
      }
      return [
        { label: "暂存文件", act: () => this.stageThis() },
        { label: "放弃文件…", danger: true, disabled: !this.lines.length, act: () => this.askDiscardFile() },
      ];
    },
  },
  watch: {
    "store.selectedPath"() { this.resetState(); },
    "store.selectedCommit"() { this.resetState(); },
    "store.selectedStaged"() { this.resetState(); },
    "store.commitPath"() { this.resetState(); },
    "store.selectedStash"() { this.resetState(); },
    "store.stashPath"() { this.resetState(); },
  },
  mounted() {
    window.addEventListener("mousedown", this.onDocDown);
    window.addEventListener("keydown", this.onDocKey);
  },
  beforeUnmount() {
    window.removeEventListener("mousedown", this.onDocDown);
    window.removeEventListener("keydown", this.onDocKey);
  },
  methods: {
    splitPath,
    resetState() { this.confirm = null; this.menu = null; },
    onDocDown(e) {
      const t = e.target;
      if (this.menu && !(t.closest && (t.closest(".diff-menu") || t.closest(".diff-more")))) this.menu = null;
    },
    onDocKey(e) {
      if (e.key !== "Escape") return;
      if (this.menu) this.menu = null;
      else if (this.confirm) this.confirm = null;
    },
    toggleMenu(e) {
      if (this.menu) { this.menu = null; return; }
      const r = e.currentTarget.getBoundingClientRect();
      const h = this.menuItems.length * 30 + 12;
      const w = 148;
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
