<template>
  <div class="toolbar">
    <div class="brand">
      <div class="logo">G</div>
      <span class="name">GitDesk</span>
      <span class="sub">v{{ version }}</span>
    </div>
    <button class="tbtn" :disabled="store.busy || !store.repo" @click="run('fetch', '抓取完成')"><span class="ico">⬇</span>抓取<span class="en">Fetch</span></button>
    <button class="tbtn" :disabled="store.busy || !store.repo" @click="run('pull', '拉取完成')"><span class="ico">⤓</span>拉取<span class="en">Pull</span></button>
    <button class="tbtn primary" :disabled="store.busy || !store.repo" @click="run('push', '推送完成')">
      <span class="ico">⤴</span>推送<span class="en">Push</span>
      <span class="count" v-if="store.repo && store.repo.ahead">{{ store.repo.ahead }}</span>
    </button>
    <div class="tsep"></div>
    <button class="tbtn primary" :disabled="!store.repo" @click="store.commitTrigger++"><span class="ico">✓</span>提交<span class="en">Commit</span></button>
    <button class="tbtn" @click="demo('分支管理 forthcoming')"><span class="ico">⑂</span>分支<span class="en">Branch</span></button>
    <button class="tbtn" @click="demo('合并 forthcoming')"><span class="ico">⇄</span>合并<span class="en">Merge</span></button>
    <button class="tbtn" @click="demo('贮藏 forthcoming')"><span class="ico">🗃</span>贮藏<span class="en">Stash</span></button>
    <div class="tsep"></div>
    <button class="tbtn" @click="$emit('open-settings')"><span class="ico">⚙</span>设置<span class="en">Settings</span></button>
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
    return { store, version: "0.1.0" };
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