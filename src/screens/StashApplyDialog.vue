<template>
  <div class="overlay" @mousedown.self="requestClose" @keydown.esc="requestClose">
    <div class="modal stash-modal" ref="modal" tabindex="-1">
      <div class="modal-head">
        <span class="t">应用贮藏</span>
        <button class="x" title="关闭" :disabled="busy" @click="requestClose">✕</button>
      </div>

      <div class="modal-body">
        <div class="sync-intro">
          <span class="sync-ico info">↑</span>
          <div class="sync-intro-text">
            <div class="sync-lead">把这次贮藏里的改动重新放回工作区。</div>
            <div class="sync-sub">应用不会改写提交历史；若内容冲突，贮藏记录会保留。</div>
          </div>
        </div>

        <div class="stash-card">
          <div class="stash-card-top">
            <span class="st-ref">{{ info.reflog }}</span>
            <span class="st-hash" v-if="info.hash">{{ info.hash }}</span>
            <span class="st-time" v-if="info.time">{{ relDate(info.time) }}</span>
          </div>
          <div class="st-msg" :title="info.message">{{ info.message || "（无描述）" }}</div>
          <div class="st-files" v-if="fileCount">包含 {{ fileCount }} 个文件的改动</div>
        </div>

        <div class="sync-section-title">选项</div>
        <label class="opt-row stash-opt" :class="{ on: deleteAfter }">
          <input type="checkbox" v-model="deleteAfter" :disabled="busy" />
          <span>
            <span class="o-t">应用后删除记录</span>
            <span class="o-d">相当于 git stash pop；不勾选则保留记录，之后还能再次应用。</span>
          </span>
        </label>
        <label class="opt-row stash-opt" :class="{ on: reindex }">
          <input type="checkbox" v-model="reindex" :disabled="busy" />
          <span>
            <span class="o-t">恢复暂存区状态</span>
            <span class="o-d">尽量还原贮藏时已暂存 / 未暂存的分界（--index）。</span>
          </span>
        </label>

        <div v-if="error" class="sync-error">{{ error }}</div>
      </div>

      <div class="modal-foot">
        <span class="meta">{{ deleteAfter ? "应用并删除这条贮藏" : "应用后仍保留这条贮藏" }}</span>
        <span class="grow"></span>
        <button type="button" class="btn" :disabled="busy" @click="requestClose">取消</button>
        <button type="button" class="btn primary" :disabled="busy" @click="submit">{{ busy ? "正在应用…" : "应用贮藏" }}</button>
      </div>
    </div>
  </div>
</template>

<script>
import { store, stashAction } from "../store.js";
import { relativeDate } from "../gitutil.js";

export default {
  name: "StashApplyDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    return { store, deleteAfter: false, reindex: false, busy: false, error: "" };
  },
  computed: {
    info() { return this.store.stashApplyPrompt || {}; },
    fileCount() { return this.store.stashFiles.length; },
  },
  mounted() {
    this.$nextTick(() => { if (this.$refs.modal) this.$refs.modal.focus(); });
  },
  methods: {
    relDate(raw) { return relativeDate(raw); },
    requestClose() {
      if (this.busy) return;
      this.$emit("close");
    },
    async submit() {
      if (this.busy || !this.info.reflog) return;
      this.error = "";
      this.busy = true;
      try {
        const text = await stashAction(this.deleteAfter ? "pop" : "apply", this.info.reflog, this.reindex);
        this.toast(text);
        this.$emit("close");
      } catch (e) {
        this.error = typeof e === "string" ? e : (e && e.message) || String(e);
      } finally { this.busy = false; }
    },
  },
};
</script>
