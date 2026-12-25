<template>
  <div class="toolbar" data-tauri-drag-region="deep">
    <div class="brand">
      <div class="logo">G</div>
      <span class="name">GitDesk</span>
    </div>
    <button class="tbtn" :data-tip="'检查远端（Fetch，抓取）\n获取远端最新提交，不改动本地'" :disabled="store.busy || !store.repo" @click="run('fetch', '检查远端完成')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6" /></svg></span>检查远端
    </button>
    <button class="tbtn" :data-tip="'拉取（Pull）\n从远端获取最新提交并合并到当前分支'" :class="{ primary: store.repo && store.repo.behind }" :disabled="store.busy || !store.repo" @click="run('pull', '拉取完成')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v14M6 13l6 6 6-6" /></svg></span>拉取
      <span class="count" v-if="store.repo && store.repo.behind">{{ store.repo.behind }}</span>
    </button>
    <button class="tbtn primary" :data-tip="'推送（Push）\n把本地提交上传到远端分支'" :disabled="store.busy || !store.repo" @click="run('push', '推送完成')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg></span>推送
      <span class="count" v-if="store.repo && store.repo.ahead">{{ store.repo.ahead }}</span>
    </button>
    <div class="tsep"></div>
    <button class="tbtn primary" :data-tip="'提交（Commit）\n提交已暂存的文件'" :disabled="!store.repo" @click="store.commitTrigger++"><span class="ico">✓</span>提交</button>
    <button class="tbtn" :data-tip="'分支管理（Branch）\n即将推出'" @click="demo('分支管理 forthcoming')"><span class="ico">⑂</span>分支</button>
    <button class="tbtn" :data-tip="'合并分支（Merge）\n即将推出'" @click="demo('合并 forthcoming')"><span class="ico">⇄</span>合并</button>
    <button class="tbtn" :data-tip="'贮藏工作区更改（Stash）\n即将推出'" @click="demo('贮藏 forthcoming')"><span class="ico">🗃</span>贮藏</button>
    <div class="tsep"></div>
    <button class="tbtn" @click="$emit('open-settings')"><span class="ico">⚙</span>设置</button>
    <div class="spacer"></div>
    <span class="busy-flag" v-if="store.busy">处理中…</span>
    <div class="search">🔍<input placeholder="搜索提交 / 分支 / 文件" /></div>
  </div>
</template>

<script>
import { store, doFetch, doPull, doPush } from "../store.js";

export default {
  name: "AppToolbar",
  inject: ["toast"],
  emits: ["open-clone", "open-settings"],
  data() {
    return { store };
  },
  methods: {
    async run(kind, okMsg) {
      const fn = { fetch: doFetch, pull: doPull, push: doPush }[kind];
      this.store.busy = true;
      try {
        const res = await fn();
        if (res && res.needsAuth) return;
        this.toast(okMsg);
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; }
    },
    demo(action) { this.toast(action); },
  },
};
</script>