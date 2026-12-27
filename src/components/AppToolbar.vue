<template>
  <div class="toolbar" data-tauri-drag-region="deep">
    <div class="brand">
      <div class="logo">G</div>
      <span class="name">GitDesk</span>
    </div>
    <button class="tbtn" :data-tip="store.repo && !store.repo.has_remote ? '检查远端（Fetch，抓取）\n当前仓库未配置远端' : '检查远端（Fetch，抓取）\n获取远端最新提交，不改动本地'" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="run('fetch', '检查远端完成')">
      <span class="ico" :class="{ spin: checking || store.netOp === 'fetch' }">
        <svg v-if="checking || store.netOp === 'fetch'" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-9-9" /><path d="M12 3 8.4.4M12 3l-3.6 2.6" /></svg>
        <svg v-else width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6" /></svg>
      </span>检查远端
    </button>
    <button class="tbtn" :data-tip="store.repo && !store.repo.has_remote ? '拉取（Pull）\n当前仓库未配置远端' : '拉取（Pull）\n从远端获取最新提交并合并到当前分支'" :class="{ primary: store.repo && store.repo.behind }" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="run('pull', '拉取完成')">
      <span class="ico" :class="{ pulling: store.netOp === 'pull' }"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v14M6 13l6 6 6-6" /></svg></span>拉取
      <span class="count" v-if="store.repo && store.repo.behind">{{ store.repo.behind }}</span>
    </button>
    <button class="tbtn" :data-tip="store.repo && !store.repo.has_remote ? '推送（Push）\n当前仓库未配置远端' : '推送（Push）\n把本地提交上传到远端分支'" :class="{ primary: store.repo && store.repo.ahead }" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="run('push', '推送完成')">
      <span class="ico" :class="{ pushing: store.netOp === 'push' }"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg></span>推送
      <span class="count" v-if="store.repo && store.repo.ahead">{{ store.repo.ahead }}</span>
    </button>
    <div class="tsep"></div>
    <button class="tbtn" :data-tip="'提交（Commit）\n提交已暂存的文件'" :class="{ primary: store.repo && store.repo.changes }" :disabled="!store.repo" @click="store.commitTrigger++">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5" /></svg></span>提交
      <span class="count" v-if="store.repo && store.repo.changes">{{ store.repo.changes }}</span>
    </button>
    <button class="tbtn" :data-tip="'分支管理（Branch）\n即将推出'" @click="demo('分支管理 forthcoming')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="9" r="2" /><path d="M6 7v10M18 11c0 4-5 2-10 6" /></svg></span>分支
    </button>
    <button class="tbtn" :data-tip="'合并分支（Merge）\n即将推出'" @click="demo('合并 forthcoming')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M8 13c4 0 4-1 8-1" /></svg></span>合并
    </button>
    <button class="tbtn" :data-tip="'贮藏工作区更改（Stash）\n即将推出'" @click="demo('贮藏 forthcoming')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="4" rx="1" /><path d="M5 8v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8M10 12h4" /></svg></span>贮藏
    </button>
    <div class="tsep"></div>
    <button class="tbtn" @click="$emit('open-settings')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" /></svg></span>设置
    </button>
    <div class="spacer"></div>
    <span class="busy-flag" v-if="store.busy">处理中…</span>
    <div class="search">
      <svg class="search-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
      <input placeholder="搜索提交 / 分支 / 文件" />
    </div>
  </div>
</template>

<script>
import { store, isRepoChecking, doFetch, doPull, doPush } from "../store.js";

export default {
  name: "AppToolbar",
  inject: ["toast"],
  emits: ["open-clone", "open-settings"],
  data() {
    return { store };
  },
  computed: {
    checking() {
      return isRepoChecking(this.store.repo && this.store.repo.path);
    },
  },
  methods: {
    async run(kind, okMsg) {
      const fn = { fetch: doFetch, pull: doPull, push: doPush }[kind];
      this.store.busy = true;
      this.store.netOp = kind;
      try {
        const res = await fn();
        if (res && res.needsAuth) return;
        this.toast(okMsg);
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; this.store.netOp = null; }
    },
    demo(action) { this.toast(action); },
  },
};
</script>
