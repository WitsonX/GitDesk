<template>
  <div class="overlay" @mousedown.self="requestClose" @keydown.esc="requestClose">
    <div class="modal stash-modal" ref="modal" tabindex="-1">
      <div class="modal-head">
        <span class="t">贮藏工作区更改</span>
        <button class="x" title="关闭" :disabled="busy" @click="requestClose">✕</button>
      </div>

      <div class="modal-body">
        <div class="sync-intro">
          <span class="sync-ico info">↓</span>
          <div class="sync-intro-text">
            <div class="sync-lead">把当前未提交的改动收起，工作区回到上次提交的状态。</div>
            <div class="sync-sub">之后可以在左侧「贮藏」里查看改动内容，或重新应用回来。</div>
          </div>
        </div>

        <div class="field">
          <label for="stash-desc">描述</label>
          <input id="stash-desc" ref="desc" class="input" v-model="message"
                 :placeholder="defaultHint" :disabled="busy"
                 autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
                 @keydown.enter.prevent="submit" />
          <div class="field-hint">留空则自动生成 <code>WIP on 分支名: …</code>，写清楚一点以后更好找。</div>
        </div>

        <div class="sync-section-title">选项</div>
        <label class="opt-row stash-opt" :class="{ on: keepIndex }">
          <input type="checkbox" v-model="keepIndex" :disabled="busy" />
          <span>
            <span class="o-t">保留已暂存的改动</span>
            <span class="o-d">已暂存的文件留在暂存区，只收起未暂存的改动。</span>
          </span>
        </label>
        <label class="opt-row stash-opt" :class="{ on: includeUntracked }">
          <input type="checkbox" v-model="includeUntracked" :disabled="busy" />
          <span>
            <span class="o-t">包含未跟踪的文件</span>
            <span class="o-d">新建但还没有 git add 的文件也一起收起。</span>
          </span>
        </label>

        <div v-if="error" class="sync-error">{{ error }}</div>
      </div>

      <div class="modal-foot">
        <span class="meta">{{ changesText }}</span>
        <span class="grow"></span>
        <button type="button" class="btn" :disabled="busy" @click="requestClose">取消</button>
        <button type="button" class="btn primary" :disabled="busy" @click="submit">{{ busy ? "正在贮藏…" : "贮藏" }}</button>
      </div>
    </div>
  </div>
</template>

<script>
import { store, stashSave } from "../store.js";

export default {
  name: "StashDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    return { store, message: "", keepIndex: false, includeUntracked: false, busy: false, error: "" };
  },
  computed: {
    defaultHint() {
      const b = this.store.repo && this.store.repo.branch;
      return b ? `留空则自动生成：WIP on ${b}: …` : "给这次贮藏起个名字（可选）";
    },
    changesText() {
      const n = (this.store.entries || []).length;
      return n ? `当前有 ${n} 项未提交的更改` : "当前工作区没有未提交的更改";
    },
  },
  mounted() {
    this.$nextTick(() => { if (this.$refs.desc) this.$refs.desc.focus(); });
  },
  methods: {
    requestClose() {
      if (this.busy) return;
      this.$emit("close");
    },
    async submit() {
      if (this.busy) return;
      this.error = "";
      this.busy = true;
      try {
        const text = await stashSave({
          message: this.message,
          keepIndex: this.keepIndex,
          includeUntracked: this.includeUntracked,
        });
        this.toast(text);
        this.$emit("close");
      } catch (e) {
        this.error = typeof e === "string" ? e : (e && e.message) || String(e);
      } finally { this.busy = false; }
    },
  },
};
</script>
