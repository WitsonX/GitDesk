<template>
  <div class="overlay" @mousedown.self="$emit('close')">
    <div class="modal">
      <div class="modal-head">
        <span class="t">克隆 / 新建仓库</span>
        <button class="x" title="关闭" @click="$emit('close')">✕</button>
      </div>
      <div class="modal-tabs">
        <button v-for="t in tabs" :key="t.id" :class="{ active: tab === t.id }" @click="tab = t.id">{{ t.label }}</button>
      </div>
      <form @submit.prevent="submit">
        <div class="modal-body">
          <div v-if="tab === 'clone'">
            <div class="field">
              <label>源 URL <span class="req">*</span></label>
              <input class="input mono" v-model="url" placeholder="https://… 或 git@… 或本地路径" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
              <div class="hint">支持 HTTPS / SSH / 本地路径</div>
            </div>
            <div class="field">
              <label>目标路径 <span class="req">*</span></label>
              <div class="with-btn">
                <input class="input mono" v-model="dest" placeholder="克隆到的文件夹" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
                <button type="button" class="btn" @click="pick">浏览…</button>
              </div>
            </div>
            <div class="adv-toggle" @click="advOpen = !advOpen"><span>{{ advOpen ? "▾" : "▸" }}</span> 高级选项</div>
            <div class="adv-box" v-if="advOpen">
              <div class="field">
                <label>浅克隆深度</label>
                <input class="input" type="number" min="1" v-model="depth" placeholder="留空 = 完整历史" />
                <div class="hint">只拉取最近 N 次提交（ forthcoming）</div>
              </div>
            </div>
          </div>

          <div v-else-if="tab === 'init'">
            <div class="field">
              <label>目标路径 <span class="req">*</span></label>
              <div class="with-btn">
                <input class="input mono" v-model="dest" placeholder="新仓库文件夹" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
                <button type="button" class="btn" @click="pick">浏览…</button>
              </div>
            </div>
            <div class="field">
              <label>初始分支</label>
              <input class="input mono" v-model="branch" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </div>
          </div>

          <div v-else>
            <div class="field">
              <label>本地仓库路径 <span class="req">*</span></label>
              <div class="with-btn">
                <input class="input mono" v-model="dest" placeholder="选择已存在的 Git 仓库文件夹" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
                <button type="button" class="btn" @click="pick">浏览…</button>
              </div>
              <div class="hint">文件夹需已包含 .git；添加后进入主窗口</div>
            </div>
          </div>
        </div>
        <div class="modal-foot">
          <span class="meta">{{ footMeta }}</span>
          <span class="grow"></span>
          <button type="button" class="btn" @click="$emit('close')">取消</button>
          <button type="submit" class="btn primary" :disabled="busy">{{ busy ? "处理中…" : goLabel }}</button>
        </div>
      </form>
    </div>
  </div>
</template>

<script>
import { cloneRepo, initRepo, addRepoPaths } from "../store.js";
import { pickFolder } from "../dialog.js";
import { homeDir, join } from "@tauri-apps/api/path";

function repoNameFromUrl(url) {
  const s = String(url || "").trim().replace(/[\\/]+$/, "").replace(/\.git$/i, "");
  const m = s.match(/[^\\/:]+$/);
  return m ? m[0] : "";
}

export default {
  name: "CloneDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    return {
      tab: "clone", advOpen: false, busy: false,
      url: "", dest: "", branch: "main", depth: "", autoDest: "",
      tabs: [
        { id: "clone", label: "克隆远程仓库", go: "克隆" },
        { id: "init", label: "新建本地仓库", go: "创建" },
        { id: "add", label: "添加已有仓库", go: "添加" },
      ],
    };
  },
  watch: {
    async url(val) {
      if (this.tab !== "clone") return;
      if (this.dest.trim() && this.dest !== this.autoDest) return;
      const name = repoNameFromUrl(val);
      if (!name) { this.dest = ""; this.autoDest = ""; return; }
      try {
        const home = await homeDir();
        const next = await join(home, name);
        if (!this.dest.trim() || this.dest === this.autoDest) { this.dest = next; this.autoDest = next; }
      } catch {}
    },
  },
  computed: {
    activeTab() { return this.tabs.find((t) => t.id === this.tab); },
    goLabel() { return this.activeTab.go; },
    footMeta() {
      if (this.tab === "clone") return "git clone 到目标路径";
      if (this.tab === "init") return "在目标路径执行 git init";
      return "仅打开已有仓库";
    },
  },
  methods: {
    async pick() {
      const dir = await pickFolder("选择目标文件夹");
      if (!dir) return;
      this.dest = dir;
      this.autoDest = "";
    },
    async submit() {
      if (!this.dest.trim()) { this.toast("请选择目标路径"); return; }
      this.busy = true;
      try {
        if (this.tab === "clone") {
          if (!this.url.trim()) { this.toast("请填写源 URL"); this.busy = false; return; }
          await cloneRepo(this.url.trim(), this.dest.trim());
          this.toast("克隆完成");
        } else if (this.tab === "init") {
          await initRepo(this.dest.trim(), this.branch.trim());
          this.toast("已创建仓库");
        } else {
          await addRepoPaths([this.dest.trim()]);
        }
        this.$emit("close");
      } catch (e) { this.toast(String(e)); } finally { this.busy = false; }
    },
  },
};
</script>