<template>
  <div class="diff">
    <template v-if="curPath">
      <div class="diff-head">
        <span class="path"><span style="color:var(--text-3)">{{ splitPath(curPath).dir }}</span><b>{{ splitPath(curPath).name }}</b></span>
        <span class="stats"><span class="plus">+{{ stats.plus }}</span> <span class="minus">−{{ stats.minus }}</span></span>
        <span class="acts" v-if="!commitMode">
          <a v-if="!store.selectedStaged" @click="stageThis">暂存此文件</a>
          <a v-else @click="unstageThis">取消暂存</a>
          <a class="danger" @click="demo('丢弃更改 forthcoming')">丢弃更改</a>
        </span>
        <span class="commit-tag" v-else>提交 {{ commitShort }}</span>
      </div>
      <div class="diff-body" v-if="lines.length">
        <div v-for="(l, i) in lines" :key="i" class="dline" :class="l.type">
          <span class="ln">{{ l.ln }}</span><span class="code">{{ l.code }}</span>
        </div>
      </div>
      <div class="empty" v-else>{{ commitMode ? "该文件在此提交中无差异" : "无差异（可能是新增文件或已暂存）" }}</div>
    </template>
    <div class="empty" v-else>{{ commitMode ? "选择左侧文件查看该提交的差异" : "选择一个文件查看差异" }}</div>
  </div>
</template>

<script>
import { store, stage, unstage, selectedCommitInfo } from "../store.js";
import { parseDiff, diffStats, splitPath } from "../gitutil.js";

export default {
  name: "DiffPane",
  inject: ["toast"],
  data() {
    return { store };
  },
  computed: {
    commitMode() { return !!this.store.selectedCommit; },
    curPath() { return this.commitMode ? this.store.commitPath : this.store.selectedPath; },
    curDiff() { return this.commitMode ? this.store.commitDiff : this.store.diff; },
    lines() { return parseDiff(this.curDiff); },
    stats() { return diffStats(this.curDiff); },
    commitShort() { const c = selectedCommitInfo(); return c ? c.short : ""; },
  },
  methods: {
    splitPath,
    async stageThis() { await stage([this.store.selectedPath]); },
    async unstageThis() { await unstage([this.store.selectedPath]); },
    demo(action) { this.toast(action); },
  },
};
</script>