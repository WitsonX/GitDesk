<template>
  <div class="overlay" @mousedown.self="$emit('close')" @keydown.esc="$emit('close')">
    <div class="modal commit-modal">
      <div class="modal-head">
        <span class="t">{{ title }}</span>
        <button class="x" title="关闭" @click="$emit('close')">✕</button>
      </div>
      <form @submit.prevent="submit">
        <div class="modal-body">
          <div class="init-note">
            <template v-if="kind === 'branch'">基于提交 <code>{{ commit.short }}</code>「{{ commit.subject }}」创建新分支，不会切换当前分支。</template>
            <template v-else-if="kind === 'checkout'">检出提交 <code>{{ commit.short }}</code>「{{ commit.subject }}」后，工作区会变为分离 HEAD 状态，不在任何分支上；如果之后要提交，需要先创建或检出一个分支。确定继续吗？</template>
            <template v-else-if="kind === 'tag'">在提交 <code>{{ commit.short }}</code>「{{ commit.subject }}」上创建标签。</template>
            <template v-else-if="kind === 'reset'">将把当前分支 <code>{{ branch }}</code> 重置到 <code>{{ commit.short }}</code>「{{ commit.subject }}」，该提交之后的分支提交将从当前分支移除。</template>
            <template v-else-if="kind === 'revert'">将在当前分支新增一个反向提交，把 <code>{{ commit.short }}</code>「{{ commit.subject }}」的改动撤回；不改写提交历史，若与当前内容冲突会自动中止。</template>
            <template v-else-if="kind === 'cherrypick'">将把提交 <code>{{ commit.short }}</code>「{{ commit.subject }}」的改动应用到当前分支 <code>{{ branch }}</code>，产生一个新提交；若冲突会自动中止。</template>
          </div>
          <template v-if="kind === 'branch'">
            <div class="field" style="margin-bottom:0">
              <label>分支名</label>
              <input ref="first" class="input mono" v-model="name" placeholder="如 feature/login" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
              <div class="hint">基于该提交创建，不切换当前分支</div>
            </div>
          </template>
          <template v-else-if="kind === 'tag'">
            <div class="field">
              <label>标签名</label>
              <input ref="first" class="input mono" v-model="name" placeholder="如 v1.0.0" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </div>
            <div class="field" style="margin-bottom:0">
              <label>说明</label>
              <input class="input" v-model="message" placeholder="可选" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
              <div class="hint">留空创建轻量标签，填写则创建附注标签</div>
            </div>
          </template>
          <template v-else-if="kind === 'reset'">
            <div class="opt-list">
              <label v-for="m in resetModes" :key="m.value" class="opt-row" :class="{ on: mode === m.value, danger: !!m.danger }">
                <input type="radio" name="reset-mode" :value="m.value" v-model="mode" />
                <span><span class="o-t">{{ m.title }}</span><span class="o-d">{{ m.desc }}</span></span>
              </label>
            </div>
          </template>
        </div>
        <div class="modal-foot">
          <span class="meta">提交 {{ commit.short }}</span>
          <span class="grow"></span>
          <button type="button" class="btn" @click="$emit('close')">取消</button>
          <button type="submit" :class="confirmClass" :disabled="busy">{{ busy ? "处理中…" : submitLabel }}</button>
        </div>
      </form>
    </div>
  </div>
</template>

<script>
import {
  createBranch, createTag, resetToCommit, revertCommit, cherryPickCommit, checkoutCommit,
} from "../store.js";

const TITLES = {
  branch: "创建分支",
  checkout: "检出提交",
  tag: "创建标签",
  reset: "重置当前分支",
  revert: "提交回滚",
  cherrypick: "遴选",
};

const SUBMITS = {
  branch: "创建分支",
  checkout: "确定",
  tag: "创建标签",
  reset: "确认重置",
  revert: "确认回滚",
  cherrypick: "确认遴选",
};

function errText(e) {
  return typeof e === "string" ? e : (e && e.message) || String(e);
}

export default {
  name: "CommitActionDialog",
  inject: ["toast"],
  emits: ["close"],
  props: {
    kind: { type: String, required: true },
    commit: { type: Object, required: true },
    branch: { type: String, default: "" },
  },
  data() {
    return {
      name: "",
      message: "",
      mode: "soft",
      busy: false,
      resetModes: [
        { value: "soft", title: "软重置", desc: "只移动分支指针，所有改动保留在暂存区" },
        { value: "mixed", title: "混合重置", desc: "移动分支指针，改动保留在工作区但取消暂存" },
        { value: "hard", title: "硬重置", desc: "移动分支指针，丢弃已跟踪文件的未提交改动（含已暂存），未跟踪文件保留，无法撤销", danger: true },
      ],
    };
  },
  computed: {
    title() { return TITLES[this.kind] || ""; },
    submitLabel() { return SUBMITS[this.kind] || "确定"; },
    confirmClass() {
      if (this.kind === "reset" && this.mode === "hard") return "btn danger";
      return "btn primary";
    },
  },
  mounted() {
    this.$nextTick(() => {
      const el = this.$refs.first;
      if (el) el.focus();
    });
  },
  methods: {
    async submit() {
      if (this.busy) return;
      const hash = this.commit.hash;
      this.busy = true;
      try {
        if (this.kind === "branch") {
          const n = this.name.trim();
          if (!n) throw "分支名不能为空";
          await createBranch(n, hash);
          this.toast(`已创建分支「${n}」`);
        } else if (this.kind === "checkout") {
          const short = await checkoutCommit(hash);
          this.toast(`已检出到 ${short}（分离 HEAD）`);
        } else if (this.kind === "tag") {
          const n = this.name.trim();
          if (!n) throw "标签名不能为空";
          await createTag(n, hash, this.message.trim());
          this.toast(`已创建标签「${n}」`);
        } else if (this.kind === "reset") {
          await resetToCommit(hash, this.mode);
          this.toast(`已重置到 ${this.commit.short}`);
        } else if (this.kind === "revert") {
          const short = await revertCommit(hash);
          this.toast(`已创建回滚提交 ${short}`);
        } else if (this.kind === "cherrypick") {
          const short = await cherryPickCommit(hash);
          this.toast(`已遴选为新提交 ${short}`);
        }
        this.$emit("close");
      } catch (e) {
        this.toast(errText(e));
      } finally {
        this.busy = false;
      }
    },
  },
};
</script>
