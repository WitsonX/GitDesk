<template>
  <div class="overlay" @mousedown.self="$emit('close')">
    <div class="modal init-modal">
      <div class="modal-head">
        <span class="t">创建本地仓库</span>
        <button class="x" title="关闭" @click="$emit('close')">✕</button>
      </div>
      <form @submit.prevent="submit">
        <div class="modal-body">
          <div class="init-note">该文件夹不是 Git 仓库，要在其中执行 <code>git init</code> 吗？</div>
          <div class="field">
            <label>文件夹</label>
            <input class="input mono" :value="path" readonly />
          </div>
          <div class="field" style="margin-bottom:0">
            <label>初始分支</label>
            <input class="input mono" v-model="branch" placeholder="main" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
            <div class="hint">创建后立即打开该仓库</div>
          </div>
        </div>
        <div class="modal-foot">
          <span class="meta">即将在以上文件夹中创建仓库</span>
          <span class="grow"></span>
          <button type="button" class="btn" @click="$emit('close')">取消</button>
          <button type="submit" class="btn primary" :disabled="busy">{{ busy ? "创建中…" : "创建仓库" }}</button>
        </div>
      </form>
    </div>
  </div>
</template>

<script>
import { initRepo } from "../store.js";

function defaultBranch() {
  try {
    const prefs = JSON.parse(localStorage.getItem("gitdesk.prefs")) || {};
    return prefs.defaultBranch || "main";
  } catch {
    return "main";
  }
}

export default {
  name: "InitRepoDialog",
  inject: ["toast"],
  emits: ["close"],
  props: { path: { type: String, required: true } },
  data() {
    return { branch: defaultBranch(), busy: false };
  },
  methods: {
    async submit() {
      this.busy = true;
      try {
        await initRepo(this.path, this.branch.trim());
        this.toast("已创建仓库");
        this.$emit("close");
      } catch (e) { this.toast(String(e)); } finally { this.busy = false; }
    },
  },
};
</script>
