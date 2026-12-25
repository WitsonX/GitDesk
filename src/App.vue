<template>
  <div class="shell">
    <MainWindow @open-clone="showClone = true" @open-settings="showSettings = true" />

    <CloneDialog v-if="showClone" @close="showClone = false" />
    <SettingsDialog v-if="showSettings" @close="showSettings = false" />
    <InitRepoDialog v-if="store.pendingInit" :path="store.pendingInit" @close="store.pendingInit = null" />
    <RemoteLoginDialog v-if="store.authPrompt" :info="store.authPrompt" @close="closeAuthPrompt" />

    <div class="toast" :class="{ show: toastVisible }">{{ toastText }}</div>
  </div>
</template>

<script>
import { store, openRepo, closeAuthPrompt, scheduleBadges } from "./store.js";
import { rememberRepo, recentRepos } from "./recent.js";
import MainWindow from "./screens/MainWindow.vue";
import CloneDialog from "./screens/CloneDialog.vue";
import SettingsDialog from "./screens/SettingsDialog.vue";
import InitRepoDialog from "./screens/InitRepoDialog.vue";
import RemoteLoginDialog from "./screens/RemoteLoginDialog.vue";

function readPrefs() {
  try { return JSON.parse(localStorage.getItem("gitdesk.prefs")) || {}; } catch { return {}; }
}

export default {
  name: "App",
  components: { MainWindow, CloneDialog, SettingsDialog, InitRepoDialog, RemoteLoginDialog },
  data() {
    return { store, showClone: false, showSettings: false, toastText: "", toastVisible: false, toastTimer: null };
  },
  provide() {
    return { toast: this.toast };
  },
  watch: {
    "store.error"(msg) {
      if (msg) { this.toast(msg); this.store.error = ""; }
    },
    "store.repo"(repo) {
      if (repo) { rememberRepo(repo); this.store.repos = recentRepos(); scheduleBadges(); }
    },
  },
  mounted() {
    if (/Mac/i.test(navigator.userAgent)) document.body.classList.add("mac");
    this.autoOpen();
    scheduleBadges();
  },
  methods: {
    closeAuthPrompt,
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