<template>
  <div class="overlay" @mousedown.self="close" @keydown.esc="close">
    <div class="modal rewrite-modal" ref="modal" tabindex="-1">
      <div class="modal-head">
        <span class="t">{{ title }}</span>
        <button class="x" title="关闭" :disabled="!!busy" @click="close">✕</button>
      </div>

      <div class="modal-body">
        <div class="rewrite-hero">
          <span class="rewrite-ico">!</span>
          <div class="rewrite-hero-main">
            <div class="rewrite-commit">
              <code>{{ prompt.short }}</code>
              <span class="rewrite-subject" :title="prompt.subject">{{ prompt.subject }}</span>
            </div>
            <div class="rewrite-route">
              <span class="badge branch">{{ prompt.branch }}</span>
              <span class="rewrite-arrow">已推送到</span>
              <span class="badge remote">{{ prompt.upstream }}</span>
            </div>
          </div>
        </div>

        <p class="rewrite-copy" v-if="prompt.kind === 'amend'">
          更改上次提交会替换这个提交并生成新的哈希，而远端仍保留旧提交。之后再点推送会被远端拒绝，需要先同步远端提交，或者强制推送覆盖远端。
        </p>
        <p class="rewrite-copy" v-else>
          「仅本地撤销」只会把本地 <code>{{ prompt.branch }}</code> 回退到上一个提交，改动保留在暂存区；远端 <code>{{ prompt.upstream }}</code> 仍然保留这个提交，本地会因此落后 1 个提交。
        </p>

        <div class="rewrite-tip">
          <div class="rewrite-tip-t">更稳妥的做法</div>
          <div class="rewrite-tip-d">{{ safeDesc }}</div>
        </div>
      </div>

      <div class="modal-foot">
        <span class="meta">已推送到 {{ prompt.upstream }}</span>
        <span class="grow"></span>
        <button type="button" class="btn" :disabled="!!busy" @click="close">取消</button>
        <button type="button" class="btn danger" :disabled="!!busy" @click="run('confirm')">
          {{ busy === "confirm" ? "正在处理…" : confirmLabel }}
        </button>
        <button type="button" class="btn primary" :disabled="!!busy" @click="run('safe')">
          {{ busy === "safe" ? "正在处理…" : safeLabel }}
        </button>
      </div>
    </div>
  </div>
</template>

<script>
import { store } from "../store.js";

export default {
  name: "RewriteWarningDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    return { store, busy: "" };
  },
  computed: {
    prompt() { return this.store.rewritePrompt || {}; },
    title() {
      return this.prompt.kind === "amend" ? "更改已推送的提交？" : "撤销已推送的提交？";
    },
    confirmLabel() {
      return this.prompt.kind === "amend" ? "仍要更改上次提交" : "仅本地撤销";
    },
    safeLabel() {
      return this.prompt.kind === "amend" ? "改为新增提交（推荐）" : "回滚并推送（推荐）";
    },
    safeDesc() {
      return this.prompt.kind === "amend"
        ? "取消「更改上次」，保留当前提交不动，再把这次修改作为一个新提交正常推送。"
        : "创建一个反向提交撤回这次改动，并推送到远端；不会改写提交历史，也不会影响已经拉取过该提交的协作者。";
    },
  },
  mounted() {
    this.$nextTick(() => { if (this.$refs.modal) this.$refs.modal.focus(); });
  },
  methods: {
    close() {
      if (this.busy) return;
      this.$emit("close");
    },
    async run(which) {
      if (this.busy) return;
      const fn = which === "safe" ? this.prompt.safe : this.prompt.confirm;
      if (typeof fn !== "function") return;
      this.busy = which;
      try {
        await fn();
        this.busy = "";
        this.$emit("close");
      } catch (e) {
        this.busy = "";
        this.toast(typeof e === "string" ? e : (e && e.message) || String(e));
      }
    },
  },
};
</script>
