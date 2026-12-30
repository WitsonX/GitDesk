<template>
  <div class="toolbar" data-tauri-drag-region="deep">
    <div class="brand">
      <svg class="logo" viewBox="100 100 824 824" aria-hidden="true">
        <defs>
          <linearGradient id="brandLogoBg" x1="0" y1="0" x2="0.8" y2="1">
            <stop offset="0" stop-color="#ffffff" />
            <stop offset="0.6" stop-color="#f1f6ff" />
            <stop offset="1" stop-color="#dbe8fd" />
          </linearGradient>
        </defs>
        <rect x="100" y="100" width="824" height="824" rx="186" fill="url(#brandLogoBg)" stroke="#94a3b8" stroke-opacity="0.5" stroke-width="12" />
        <path d="M424 300 L424 724" stroke="#2563eb" stroke-width="56" stroke-linecap="round" fill="none" />
        <path d="M424 596 C424 510 604 548 604 440 L604 340" stroke="#f59e0b" stroke-width="56" stroke-linecap="round" fill="none" />
        <circle cx="424" cy="300" r="64" fill="#2563eb" /><circle cx="424" cy="300" r="26" fill="#ffffff" />
        <circle cx="424" cy="724" r="64" fill="#2563eb" /><circle cx="424" cy="724" r="26" fill="#ffffff" />
        <circle cx="604" cy="340" r="64" fill="#f59e0b" /><circle cx="604" cy="340" r="26" fill="#ffffff" />
      </svg>
      <span class="name">GitDesk</span>
    </div>
    <button class="tbtn" :data-tip="store.repo && !store.repo.has_remote ? '检查远端（Fetch，抓取）\n当前仓库未配置远端' : '检查远端（Fetch，抓取）\n获取远端最新提交，不改动本地'" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="runFetch">
      <span class="ico" :class="{ spin: checking || store.netOp === 'fetch' }">
        <svg v-if="checking || store.netOp === 'fetch'" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-9-9" /><path d="M12 3 8.4.4M12 3l-3.6 2.6" /></svg>
        <svg v-else width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6" /></svg>
      </span>检查远端
    </button>
    <button class="tbtn" :data-tip="pullTip" :class="{ primary: store.repo && store.repo.behind }" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="pullClick">
      <span class="ico" :class="{ pulling: store.netOp === 'pull' }"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v14M6 13l6 6 6-6" /></svg></span>拉取
      <span class="count" v-if="store.repo && store.repo.behind">{{ store.repo.behind }}</span>
    </button>
    <button class="tbtn" :data-tip="pushTip" :class="{ primary: store.repo && store.repo.ahead }" :disabled="store.busy || !store.repo || !store.repo.has_remote" @click="pushClick">
      <span class="ico" :class="{ pushing: store.netOp === 'push' }"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg></span>推送
      <span class="count" v-if="store.repo && store.repo.ahead">{{ store.repo.ahead }}</span>
    </button>
    <div class="tsep"></div>
    <button class="tbtn" :data-tip="'提交（Commit）\n提交已暂存的文件'" :class="{ primary: store.repo && store.repo.changes }" :disabled="!store.repo" @click="store.commitTrigger++">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5" /></svg></span>提交
      <span class="count" v-if="store.repo && store.repo.changes">{{ store.repo.changes }}</span>
    </button>
    <button class="tbtn" :data-tip="'分支（Branch）\n新建分支，或删除本地 / 远端分支'" :disabled="store.busy || !store.repo" @click="store.branchPrompt = true">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="9" r="2" /><path d="M6 7v10M18 11c0 4-5 2-10 6" /></svg></span>分支
    </button>
    <button class="tbtn" :data-tip="mergeTip" :disabled="store.busy || !store.repo || store.repo.merging || store.repo.rebasing" @click="store.mergePrompt = true">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M8 13c4 0 4-1 8-1" /></svg></span>合并
    </button>
    <button class="tbtn" :data-tip="'贮藏工作区更改（Stash）\n填写描述与选项后收起改动；左侧「贮藏」里可查看或恢复'" :disabled="store.busy || !store.repo" @click="stashClick">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="4" rx="1" /><path d="M5 8v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8M10 12h4" /></svg></span>贮藏
    </button>
    <div class="tsep"></div>
    <button class="tbtn" @click="$emit('open-settings')">
      <span class="ico"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" /></svg></span>设置
    </button>
    <div class="spacer"></div>
    <span class="busy-flag" v-if="store.busy">处理中…</span>
    <div class="search-wrap" ref="searchWrap">
      <div class="search" :class="{ disabled: !store.repo }">
        <svg class="search-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
        <input ref="searchInput" v-model="q" :disabled="!store.repo" placeholder="搜索提交 / 分支 / 文件"
               autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
               @focus="onSearchFocus" @keydown.down.prevent="moveActive(1)" @keydown.up.prevent="moveActive(-1)"
               @keydown.enter.prevent="onSearchEnter" @keydown.esc.stop="onEsc" />
        <span v-if="q" class="search-x" @mousedown.prevent @click="clearQ">✕</span>
      </div>
      <div v-if="searchOpen" class="search-drop" @mousedown.prevent>
        <template v-for="sec in sections" :key="sec.key">
          <template v-if="sec.items.length">
            <div class="sd-head"><span>{{ sec.title }}</span><span v-if="sec.key === 'commit' && commitTotal > 1" class="sd-show-all" :data-tip="'快捷键 ' + (isWin ? 'Ctrl+Enter' : '⌘+Enter')" @mousedown.prevent @click="showAllCommits">全部 {{ commitTotal }} 个在列表中显示<kbd class="sd-kbd">{{ isWin ? "Ctrl+Enter" : "⌘+Enter" }}</kbd></span></div>
            <div v-for="entry in sec.items" :key="sec.key + ':' + entry.key" class="sd-item"
                 :class="{ active: entry.key === activeKey }" @mouseenter="setActiveKey(entry.key)" @click="pickItem(sec.key, entry)">
              <template v-if="sec.key === 'commit'">
                <div class="sd-line1"><span class="sd-hash">{{ entry.c.short }}</span><span class="sd-subj">{{ entry.c.subject }}</span></div>
                <div class="sd-line2">{{ entry.c.author }} · {{ relDate(entry.c.date) }}</div>
              </template>
              <template v-else-if="sec.key === 'branch'">
                <div class="sd-line1"><span class="sd-btag">{{ entry.b.kind === 'remote' ? '远程' : '分支' }}</span><span class="sd-subj">{{ entry.b.name }}</span></div>
              </template>
              <template v-else>
                <div class="sd-line1"><span class="sd-subj">{{ fileName(entry.path) }}</span></div>
                <div class="sd-line2">{{ entry.path }}</div>
              </template>
            </div>
          </template>
        </template>
        <div v-if="!flatEntries.length" class="sd-empty">{{ searching ? "搜索中…" : "没有匹配的提交、分支或文件" }}</div>
      </div>
    </div>
    <div v-if="isWin" class="win-ctl" data-tauri-drag-region="false">
      <button class="wc" title="最小化" @click="winMinimize">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true"><path d="M1 6h10" /></svg>
      </button>
      <button class="wc" :title="maximized ? '还原' : '最大化'" @click="winMaximize">
        <svg v-if="maximized" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true"><path d="M4 4h7v7H4z" /><path d="M1.5 9V1.5h7" /></svg>
        <svg v-else width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true"><rect x="1.5" y="1.5" width="9" height="9" /></svg>
      </button>
      <button class="wc close" title="关闭" @click="winClose">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true"><path d="M1.5 1.5l9 9M10.5 1.5l-9 9" /></svg>
      </button>
    </div>
  </div>
</template>

<script>
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { store, isRepoChecking, doFetch, doPull, doPush, getDivergenceInfo, showDivergedPrompt, showSyncPrompt, setHistoryFilter, revealCommit, showCommits, IS_WINDOWS } from "../store.js";
import { relativeDate } from "../gitutil.js";

export default {
  name: "AppToolbar",
  inject: ["toast"],
  emits: ["open-clone", "open-settings"],
  data() {
    return { store, q: "", searchOpen: false, searching: false, commitResults: [], commitTotal: 0, fileResults: [], activeIdx: 0, isWin: IS_WINDOWS, maximized: false };
  },
  computed: {
    checking() {
      return isRepoChecking(this.store.repo && this.store.repo.path);
    },
    pullTip() {
      if (!this.store.repo) return "拉取（Pull）";
      if (!this.store.repo.has_remote) return "拉取（Pull）\n当前仓库未配置远端";
      const base = this.store.repo.detached
        ? "拉取（Pull）\n当前为分离 HEAD，将先切回对应的本地分支再拉取"
        : "拉取（Pull）\n获取远端最新提交并快进到当前分支";
      return base + "\n若本地与远端各自有新提交，会先弹出「变基 / 合并」选择";
    },
    pushTip() {
      if (!this.store.repo) return "推送（Push）";
      if (!this.store.repo.has_remote) return "推送（Push）\n当前仓库未配置远端";
      return "推送（Push）\n把本地提交上传到远端分支\n若远端已有新提交，会提示先同步再推送";
    },
    mergeTip() {
      if (!this.store.repo) return "合并（Merge）";
      if (this.store.repo.rebasing) return "合并（Merge）\n变基进行中，请先完成或中止变基";
      if (this.store.repo.merging) return "合并（Merge）\n合并进行中，请先解决冲突并继续合并";
      return "根据日志合并（Merge）\n在提交日志里选一个提交合并进当前分支；也可以改用变基";
    },
    branchMatches() {
      const k = this.q.trim().toLowerCase();
      if (!k) return [];
      const list = this.store.branches.filter((b) => b.name && b.name.toLowerCase().includes(k));
      list.sort((a, b) => (a.kind === b.kind ? a.name.localeCompare(b.name) : a.kind === "local" ? -1 : 1));
      return list.slice(0, 12);
    },
    sections() {
      return [
        { key: "commit", title: "提交", items: this.commitResults.map((c) => ({ key: "c:" + c.hash, c })) },
        { key: "branch", title: "分支", items: this.branchMatches.map((b) => ({ key: "b:" + b.kind + ":" + b.name, b })) },
        { key: "file", title: "文件", items: this.fileResults.map((p) => ({ key: "f:" + p, path: p })) },
      ];
    },
    flatEntries() {
      const out = [];
      for (const s of this.sections) for (const item of s.items) out.push({ sec: s.key, entry: item });
      return out;
    },
    activeKey() {
      const e = this.flatEntries[this.activeIdx];
      return e ? e.entry.key : "";
    },
  },
  watch: {
    q(val) {
      clearTimeout(this._deb);
      if (!this.store.repo || !val.trim()) {
        this._seq = (this._seq || 0) + 1;
        this.commitResults = [];
        this.commitTotal = 0;
        this.fileResults = [];
        this.searching = false;
        this.searchOpen = false;
        return;
      }
      this.searchOpen = true;
      this.searching = true;
      this.activeIdx = 0;
      this._deb = setTimeout(() => this.runSearch(val.trim()), 180);
    },
    "store.repo.path"(val, old) {
      if (val !== old) this.resetSearch();
    },
  },
  mounted() {
    document.addEventListener("mousedown", this.onDocMouseDown);
    if (this.isWin) {
      this.syncMaximized();
      window.addEventListener("resize", this.syncMaximized);
    }
  },
  beforeUnmount() {
    clearTimeout(this._deb);
    document.removeEventListener("mousedown", this.onDocMouseDown);
    window.removeEventListener("resize", this.syncMaximized);
  },
  methods: {
    // Windows 自定义标题栏：工具栏本身就是标题栏，右侧补上窗口控制按钮
    async syncMaximized() {
      try { this.maximized = await getCurrentWindow().isMaximized(); } catch { /* 非 Tauri 环境 */ }
    },
    async winMinimize() {
      try { await getCurrentWindow().minimize(); } catch { /* 非 Tauri 环境 */ }
    },
    async winMaximize() {
      try { await getCurrentWindow().toggleMaximize(); this.syncMaximized(); } catch { /* 非 Tauri 环境 */ }
    },
    async winClose() {
      try { await getCurrentWindow().close(); } catch { /* 非 Tauri 环境 */ }
    },
    async runFetch() {
      this.store.busy = true;
      this.store.netOp = "fetch";
      try {
        const res = await doFetch();
        if (res && res.needsAuth) return;
        this.toast("检查远端完成");
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; this.store.netOp = null; }
    },
    async pullClick() {
      if (this.store.busy || !this.store.repo || !this.store.repo.has_remote) return;
      this.store.busy = true;
      this.store.netOp = "pull";
      try {
        // 拉取前先获取远端最新状态，避免基于过期的领先/落后数量做决定
        const fetched = await doFetch();
        if (fetched && fetched.needsAuth) return;
        const repo = this.store.repo;
        const ahead = (repo && repo.ahead) || 0;
        const behind = (repo && repo.behind) || 0;
        if (ahead > 0 && behind > 0) {
          const info = await getDivergenceInfo();
          await showDivergedPrompt(info, { autoPush: false });
          return;
        }
        // 分离 HEAD 即使看似同步也要走一次 pull，让后端先切回本地分支或给出明确提示
        if (behind === 0 && !(repo && repo.detached)) {
          this.toast(ahead > 0 ? "远端没有新提交，本地提交尚未推送" : "已与远端同步，无需拉取");
          return;
        }
        const res = await doPull("ff");
        if (res && res.needsAuth) return;
        if (res && res.ok) { this.toast(res.message || "拉取完成"); return; }
        if (res && res.code === "diverged") {
          await showSyncPrompt("diverged", { autoPush: false });
          return;
        }
        this.toast((res && res.message) || "拉取失败");
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; this.store.netOp = null; }
    },
    async pushClick() {
      if (this.store.busy || !this.store.repo || !this.store.repo.has_remote) return;
      this.store.busy = true;
      this.store.netOp = "push";
      try {
        const res = await doPush(false);
        if (!res || res.needsAuth) return;
        if (res.ok) { this.toast("推送完成"); return; }
        if (res.code === "rejected") {
          // 推送被拒：抓取远端最新状态后弹出「变基并推送 / 合并并推送」选择
          const prep = await showSyncPrompt("rejected", { autoPush: true });
          if (prep && prep.needsAuth) return;
          return;
        }
        this.toast(res.message || "推送失败");
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; this.store.netOp = null; }
    },
    stashClick() {
      if (this.store.busy || !this.store.repo) return;
      this.store.stashPrompt = true;
    },
    relDate(raw) { return relativeDate(raw); },
    fileName(p) { const i = p.lastIndexOf("/"); return i < 0 ? p : p.slice(i + 1); },
    onDocMouseDown(e) {
      if (this.searchOpen && this.$refs.searchWrap && !this.$refs.searchWrap.contains(e.target)) this.searchOpen = false;
    },
    onSearchFocus() {
      if (this.q.trim() && this.store.repo) {
        this.searchOpen = true;
        if (!this.commitResults.length && !this.fileResults.length) this.runSearch(this.q.trim());
      }
    },
    onEsc() {
      clearTimeout(this._deb);
      this._seq = (this._seq || 0) + 1;
      this.q = "";
      this.searchOpen = false;
      this.searching = false;
      this.commitResults = [];
      this.commitTotal = 0;
      this.fileResults = [];
      this.activeIdx = 0;
      if (this.$refs.searchInput) this.$refs.searchInput.blur();
    },
    clearQ() {
      this.q = "";
      if (this.$refs.searchInput) this.$refs.searchInput.focus();
    },
    resetSearch() {
      clearTimeout(this._deb);
      this._seq = (this._seq || 0) + 1;
      this.q = "";
      this.searchOpen = false;
      this.searching = false;
      this.commitResults = [];
      this.commitTotal = 0;
      this.fileResults = [];
      this.activeIdx = 0;
    },
    setActiveKey(key) {
      const i = this.flatEntries.findIndex((e) => e.entry.key === key);
      if (i >= 0) this.activeIdx = i;
    },
    async runSearch(query) {
      if (!this.store.repo) return;
      const seq = (this._seq = (this._seq || 0) + 1);
      try {
        const r = await invoke("search_repo", { query });
        if (seq !== this._seq) return;
        this.commitResults = (r && r.commits) || [];
        this.commitTotal = (r && r.commitTotal) || 0;
        this.fileResults = (r && r.files) || [];
      } catch (e) {
        if (seq !== this._seq) return;
        this.commitResults = [];
        this.commitTotal = 0;
        this.fileResults = [];
        this.toast(String(e));
      } finally {
        if (seq === this._seq) this.searching = false;
      }
    },
    moveActive(d) {
      if (!this.searchOpen) { if (this.q.trim()) this.onSearchFocus(); return; }
      const n = this.flatEntries.length;
      if (!n) return;
      this.activeIdx = (this.activeIdx + d + n) % n;
      this.$nextTick(() => {
        const el = this.$el.querySelector(".search-drop .sd-item.active");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
    runActive() {
      if (!this.searchOpen) { if (this.q.trim()) this.onSearchFocus(); return; }
      const e = this.flatEntries[this.activeIdx] || this.flatEntries[0];
      if (e) this.pickItem(e.sec, e.entry);
    },
    onSearchEnter(e) {
      if (e && (e.metaKey || e.ctrlKey)) {
        if (this.commitTotal > 1) this.showAllCommits();
        return;
      }
      this.runActive();
    },
    blurSearch() {
      this.searchOpen = false;
      if (this.$refs.searchInput) this.$refs.searchInput.blur();
    },
    async showAllCommits() {
      const query = this.q.trim();
      if (!query) return;
      this.blurSearch();
      let hashes = [];
      try {
        hashes = await invoke("search_all_commits", { query });
      } catch (e) { this.toast(String(e)); return; }
      if (!hashes || !hashes.length) { this.toast("没有匹配的提交"); return; }
      await showCommits(hashes);
      this.toast("已在历史列表显示这 " + hashes.length + " 个提交（左上角可清除）");
    },
    async pickItem(sec, entry) {
      if (sec === "commit") {
        this.blurSearch();
        const ok = await revealCommit(entry.c.hash);
        if (ok) {
          this.$nextTick(() => setTimeout(() => {
            const el = document.querySelector(".crow.selected");
            if (el) el.scrollIntoView({ block: "center" });
          }, 60));
        }
      } else if (sec === "branch") {
        this.blurSearch();
        await setHistoryFilter({ scope: (entry.b.kind === "remote" ? "remote:" : "branch:") + entry.b.name, file: null });
        this.toast("历史已筛选分支：" + entry.b.name);
      } else {
        this.blurSearch();
        await setHistoryFilter({ file: entry.path, scope: "all" });
        this.toast("正在查看文件提交历史：" + entry.path);
      }
    },
  },
};
</script>
