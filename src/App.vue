<template>
  <div class="shell">
    <MainWindow @open-clone="showClone = true" @open-settings="showSettings = true" />

    <CloneDialog v-if="showClone" @close="showClone = false" />
    <SettingsDialog v-if="showSettings" @close="showSettings = false" />
    <InitRepoDialog v-if="store.pendingInit" :path="store.pendingInit" @close="store.pendingInit = null" />
    <SyncDialog v-if="store.syncPrompt" @close="store.syncPrompt = null" />
    <RewriteWarningDialog v-if="store.rewritePrompt" @close="store.rewritePrompt = null" />
    <StashDialog v-if="store.stashPrompt" @close="store.stashPrompt = null" />
    <ExcludeFilesDialog v-if="store.excludePrompt" @close="store.excludePrompt = false" />
    <StashApplyDialog v-if="store.stashApplyPrompt" @close="store.stashApplyPrompt = null" />
    <BranchDialog v-if="store.branchPrompt" @close="store.branchPrompt = null" />
    <MergeDialog v-if="store.mergePrompt" @close="store.mergePrompt = null" />
    <RemoteLoginDialog v-if="store.authPrompt" :info="store.authPrompt" @close="closeAuthPrompt" />

    <div class="toast" :class="{ show: toastVisible }">{{ toastText }}</div>
  </div>
</template>

<script>
import { store, openRepo, closeAuthPrompt, scheduleBadges, refreshIfChanged, IS_WINDOWS } from "./store.js";
import MainWindow from "./screens/MainWindow.vue";
import CloneDialog from "./screens/CloneDialog.vue";
import SettingsDialog from "./screens/SettingsDialog.vue";
import InitRepoDialog from "./screens/InitRepoDialog.vue";
import RemoteLoginDialog from "./screens/RemoteLoginDialog.vue";
import SyncDialog from "./screens/SyncDialog.vue";
import RewriteWarningDialog from "./screens/RewriteWarningDialog.vue";
import StashDialog from "./screens/StashDialog.vue";
import ExcludeFilesDialog from "./screens/ExcludeFilesDialog.vue";
import StashApplyDialog from "./screens/StashApplyDialog.vue";
import BranchDialog from "./screens/BranchDialog.vue";
import MergeDialog from "./screens/MergeDialog.vue";

function readPrefs() {
  try { return JSON.parse(localStorage.getItem("gitdesk.prefs")) || {}; } catch { return {}; }
}

export default {
  name: "App",
  components: { MainWindow, CloneDialog, SettingsDialog, InitRepoDialog, RemoteLoginDialog, SyncDialog, RewriteWarningDialog, StashDialog, ExcludeFilesDialog, StashApplyDialog, BranchDialog, MergeDialog },
  data() {
    return { store, showClone: false, showSettings: false, toastText: "", toastVisible: false, toastTimer: null, refreshTimer: null };
  },
  provide() {
    return { toast: this.toast };
  },
  watch: {
    "store.error"(msg) {
      if (msg) { this.toast(msg); this.store.error = ""; }
    },
  },
  mounted() {
    if (/Mac/i.test(navigator.userAgent)) document.body.classList.add("mac");
    if (IS_WINDOWS) document.body.classList.add("win");
    this.autoOpen();
    scheduleBadges();
    window.addEventListener("focus", this.onWindowFocus);
    document.addEventListener("visibilitychange", this.onVisibilityChange);
  },
  beforeUnmount() {
    window.removeEventListener("focus", this.onWindowFocus);
    document.removeEventListener("visibilitychange", this.onVisibilityChange);
    clearTimeout(this.refreshTimer);
  },
  methods: {
    closeAuthPrompt,
    onWindowFocus() { this.scheduleExternalCheck(); },
    onVisibilityChange() { if (!document.hidden) this.scheduleExternalCheck(); },
    scheduleExternalCheck() {
      clearTimeout(this.refreshTimer);
      this.refreshTimer = setTimeout(() => { refreshIfChanged(); }, 180);
    },
    async autoOpen() {
      if (readPrefs().restore === false) return;
      const candidates = [];
      const last = localStorage.getItem("gitdesk.lastRepo");
      if (last) candidates.push(last);
      for (const r of this.store.repos) if (!candidates.includes(r.path)) candidates.push(r.path);
      for (const p of candidates) {
        await openRepo(p);
        if (this.store.repo) return;
      }
    },
    toast(msg) {
      this.toastText = msg;
      this.toastVisible = true;
      clearTimeout(this.toastTimer);
      this.toastTimer = setTimeout(() => { this.toastVisible = false; }, Math.min(8000, Math.max(2600, msg.length * 90)));
    },
  },
};
</script>