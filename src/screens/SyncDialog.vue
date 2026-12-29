<template>
  <div class="overlay" @mousedown.self="requestClose" @keydown.esc="requestClose">
    <div class="modal sync-modal" ref="modal" tabindex="-1">
      <div class="modal-head">
        <span class="t">{{ title }}</span>
        <button class="x" title="关闭" :disabled="!!busy" @click="requestClose">✕</button>
      </div>

      <div class="modal-body">
        <!-- 冲突处理 -->
        <template v-if="conflict">
          <div class="sync-intro">
            <span class="sync-ico warn">!</span>
            <div class="sync-intro-text">
              <div class="sync-lead">{{ conflict.message }}</div>
              <div class="sync-sub">{{ conflictSub }}</div>
            </div>
          </div>
          <div class="conflict-steps">
            <div class="cstep"><b>1</b><span>在编辑器里解决冲突文件中的冲突标记（<code>&lt;&lt;&lt;&lt;&lt;&lt;&lt;</code> / <code>=======</code> / <code>&gt;&gt;&gt;&gt;&gt;&gt;&gt;</code>）。</span></div>
            <div class="cstep"><b>2</b><span>把解决后的文件暂存（Stage）。</span></div>
            <div class="cstep"><b>3</b><span>点击窗口顶部的「{{ conflict.operation === "rebase" ? "继续变基" : "继续合并" }}」完成同步；也可以在这里{{ abortLabel }}。</span></div>
          </div>
          <div v-if="conflictFiles.length" class="sync-files">
            <div class="sync-files-head">冲突文件 <span class="sync-n">{{ conflictFiles.length }}</span></div>
            <div class="sync-file-list">
              <div v-for="p in conflictFiles" :key="p" class="sync-file" :title="p">{{ p }}</div>
            </div>
          </div>
          <div v-if="error" class="sync-error">{{ error }}</div>
        </template>

        <!-- 分叉 / 推送被拒选择 -->
        <template v-else>
          <div class="sync-intro">
            <span class="sync-ico" :class="mode === 'rejected' ? 'warn' : 'info'">!</span>
            <div class="sync-intro-text">
              <div class="sync-lead">{{ lead }}</div>
              <div class="sync-sub">
                <template v-if="info.has_upstream">
                  分支 <code>{{ info.branch }}</code> 与上游 <code>{{ info.upstream }}</code> 需要先整合，才能继续。
                </template>
                <template v-else>
                  当前分支 <code>{{ info.branch || "未命名分支" }}</code> 尚未关联远端跟踪分支。
                </template>
              </div>
            </div>
          </div>

          <div class="sync-chips">
            <span class="sync-chip local"><b>{{ info.ahead || 0 }}</b> 个本地独有提交</span>
            <span class="sync-chip remote"><b>{{ info.behind || 0 }}</b> 个远端新增提交</span>
          </div>

          <div class="sync-cols">
            <div class="sync-col">
              <div class="sync-col-head"><span>本地独有提交</span><span class="sync-n">{{ localCommits.length }}</span></div>
              <div class="sync-list">
                <div v-for="c in localCommits" :key="c.hash" class="sync-commit" :title="c.hash + '  ' + c.subject">
                  <span class="sc-hash">{{ c.short }}</span>
                  <span class="sc-subj">{{ c.subject }}</span>
                  <span class="sc-meta">{{ c.author }} · {{ relDate(c.date) }}</span>
                </div>
                <div v-if="!localCommits.length" class="sync-empty">没有本地独有提交</div>
              </div>
            </div>
            <div class="sync-col">
              <div class="sync-col-head"><span>远端新增提交</span><span class="sync-n">{{ remoteCommits.length }}</span></div>
              <div class="sync-list">
                <div v-for="c in remoteCommits" :key="c.hash" class="sync-commit" :title="c.hash + '  ' + c.subject">
                  <span class="sc-hash">{{ c.short }}</span>
                  <span class="sc-subj">{{ c.subject }}</span>
                  <span class="sc-meta">{{ c.author }} · {{ relDate(c.date) }}</span>
                </div>
                <div v-if="!remoteCommits.length" class="sync-empty">没有远端新增提交</div>
              </div>
            </div>
          </div>

          <div v-if="fetchError" class="sync-note amber">获取远端最新状态失败：{{ fetchError }}。以下内容可能不是最新。</div>
          <div v-if="info.dirty" class="sync-note amber">工作区有未提交的更改。变基要求工作区干净，请先提交或暂存后再选择「变基后同步」。</div>

          <div class="sync-section-title">选择整合方式</div>
          <div class="opt-list">
            <label class="opt-row" :class="{ on: strategy === 'rebase' }">
              <input type="radio" name="sync-strategy" value="rebase" v-model="strategy" :disabled="!!busy" />
              <span>
                <span class="o-t">变基后同步 <span class="badge blue">推荐</span></span>
                <span class="o-d">把本地提交依次重放到远端提交之后，历史保持线性；本地提交的哈希会改变。</span>
              </span>
            </label>
            <label class="opt-row" :class="{ on: strategy === 'merge' }">
              <input type="radio" name="sync-strategy" value="merge" v-model="strategy" :disabled="!!busy" />
              <span>
                <span class="o-t">合并后同步</span>
                <span class="o-d">保留双方的提交，并创建一个合并提交；适合想保留真实分叉历史的情况。</span>
              </span>
            </label>
          </div>

          <div v-if="mode === 'rejected'" class="sync-more">
            <button type="button" class="link-btn" :disabled="!!busy" @click="showForce = !showForce">
              {{ showForce ? "收起强制推送选项" : "仍然要用本地提交覆盖远端？" }}
            </button>
            <div v-if="showForce" class="sync-advanced">
              <div class="sync-advanced-title">强制推送（覆盖远端）</div>
              <p>会用你本地的提交覆盖远端 <code>{{ info.upstream || "上游分支" }}</code> 上尚未整合的提交。若其他人已经拉取或推送过这些提交，他们的工作可能丢失。</p>
              <label class="checkrow">
                <input type="checkbox" v-model="forceAck" :disabled="!!busy" />
                我确认远端这些提交可以丢弃，且没有其他人依赖它们
              </label>
              <button type="button" class="btn danger sync-force-btn" :disabled="!!busy || !forceAck" @click="forcePush">
                {{ busy === "force" ? "正在强制推送…" : "强制推送并覆盖远端" }}
              </button>
            </div>
          </div>

          <div v-if="error" class="sync-error">{{ error }}</div>
        </template>
      </div>

      <div class="modal-foot">
        <template v-if="conflict">
          <span class="meta">{{ conflictFiles.length ? `共 ${conflictFiles.length} 个冲突文件` : "操作已暂停" }}</span>
          <span class="grow"></span>
          <button type="button" class="btn" :disabled="!!busy" @click="openFolder">打开仓库文件夹</button>
          <button type="button" class="btn danger" :disabled="!!busy" @click="abortConflict">{{ busy === "abort" ? "正在中止…" : abortLabel }}</button>
          <button type="button" class="btn primary" :disabled="!!busy" @click="requestClose">知道了，去解决</button>
        </template>
        <template v-else>
          <span class="meta">不会自动贮藏工作区改动</span>
          <span class="grow"></span>
          <button type="button" class="btn" :disabled="!!busy" @click="requestClose">取消</button>
          <button type="button" class="btn primary" :disabled="!!busy" @click="chooseSync">{{ primaryLabel }}</button>
        </template>
      </div>
    </div>
  </div>
</template>

<script>
import {
  store, doPull, doPush, refreshDivergence, rebaseAbort, abortMerge, openIn,
} from "../store.js";
import { relativeDate } from "../gitutil.js";
import { confirmDialog } from "../dialog.js";

const CONFLICT_CODES = new Set(["DD", "AU", "UD", "UA", "DU", "AA", "UU"]);

export default {
  name: "SyncDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    return {
      store,
      strategy: "rebase",
      busy: "",
      error: "",
      conflict: null,
      showForce: false,
      forceAck: false,
    };
  },
  computed: {
    prompt() { return this.store.syncPrompt || {}; },
    info() { return this.prompt.info || {}; },
    mode() { return this.prompt.mode || "diverged"; },
    localCommits() { return this.info.local || []; },
    remoteCommits() { return this.info.remote || []; },
    title() {
      if (this.conflict) return "同步遇到冲突";
      return this.mode === "rejected" ? "远端有新提交，无法推送" : "本地与远端已分叉";
    },
    lead() {
      if (this.mode === "rejected") {
        return "推送被远端拒绝：远端分支上还有你本地没有的提交。请先整合远端提交，再重新推送。";
      }
      return "本地和远端各自新增了提交，需要先把两边整合到一起，才能继续同步。";
    },
    primaryLabel() {
      if (this.busy === "sync") return this.strategy === "rebase" ? "正在变基…" : "正在合并…";
      if (this.busy === "push") return "正在推送…";
      if (this.mode === "rejected") return this.strategy === "rebase" ? "变基并推送" : "合并并推送";
      return this.strategy === "rebase" ? "变基并同步" : "合并并同步";
    },
    abortLabel() {
      return this.conflict && this.conflict.operation === "merge" ? "中止合并" : "中止变基";
    },
    conflictSub() {
      return this.conflict && this.conflict.operation === "merge"
        ? "合并已暂停，当前分支上还有未解决的冲突。"
        : "变基已暂停，当前分支正在重放本地提交。";
    },
    conflictFiles() {
      return this.store.entries
        .filter((e) => CONFLICT_CODES.has((e.x || "") + (e.y || "")))
        .map((e) => e.path);
    },
  },
  mounted() {
    const info = this.info;
    if (info.rebasing) {
      this.conflict = { operation: "rebase", message: "上一次变基尚未完成，请先解决冲突并继续，或中止变基。" };
    } else if (info.merging) {
      this.conflict = { operation: "merge", message: "上一次合并尚未完成，请先解决冲突并继续，或中止合并。" };
    }
    this.$nextTick(() => { if (this.$refs.modal) this.$refs.modal.focus(); });
  },
  methods: {
    relDate(raw) { return relativeDate(raw); },
    requestClose() {
      if (this.busy) return;
      this.$emit("close");
    },
    async chooseSync() {
      if (this.busy) return;
      this.error = "";
      this.busy = "sync";
      try {
        const res = await doPull(this.strategy);
        if (res && res.needsAuth) { this.busy = ""; this.$emit("close"); return; }
        if (!res || !res.ok) {
          if (res && res.code === "conflict") {
            this.busy = "";
            this.conflict = {
              operation: this.strategy === "rebase" ? "rebase" : "merge",
              message: res.message || "同步过程中出现冲突，操作已暂停。",
            };
            return;
          }
          this.error = (res && res.message) || "同步失败，请稍后重试";
          this.busy = "";
          return;
        }

        if (this.prompt.autoPush) {
          this.busy = "push";
          const pushed = await doPush(false);
          if (pushed && pushed.needsAuth) { this.busy = ""; this.$emit("close"); return; }
          if (pushed && pushed.ok) {
            this.toast(this.strategy === "rebase" ? "已变基并推送到远端" : "已合并并推送到远端");
            this.busy = "";
            this.$emit("close");
            return;
          }
          await refreshDivergence(pushed && pushed.code === "rejected");
          if (pushed && pushed.code === "rejected") {
            this.error = "推送再次被拒绝：远端又有了新提交，请重新选择整合方式。";
          } else {
            this.error = (pushed && pushed.message) || "同步已完成，但推送失败，请稍后重试。";
          }
          this.busy = "";
          return;
        }

        this.toast(this.strategy === "rebase" ? "已变基并同步远端提交" : "已合并并同步远端提交");
        this.busy = "";
        this.$emit("close");
      } catch (e) {
        this.error = typeof e === "string" ? e : (e && e.message) || String(e);
        this.busy = "";
      }
    },
    async forcePush() {
      if (this.busy || !this.forceAck) return;
      this.error = "";
      this.busy = "force";
      try {
        const res = await doPush(true);
        if (res && res.needsAuth) { this.busy = ""; this.$emit("close"); return; }
        if (res && res.ok) {
          this.toast("已强制推送，远端分支已更新");
          this.busy = "";
          this.$emit("close");
          return;
        }
        this.error = (res && res.message) || "强制推送失败，请重新同步后再试";
        await refreshDivergence(true);
        this.busy = "";
      } catch (e) {
        this.error = String(e);
        this.busy = "";
      }
    },
    async abortConflict() {
      if (this.busy || !this.conflict) return;
      const isMerge = this.conflict.operation === "merge";
      const label = isMerge ? "合并" : "变基";
      const ok = await confirmDialog(`中止${label}会丢弃本次同步中的冲突解决进度，并恢复到${label}前的状态。确定中止？`);
      if (!ok) return;
      this.busy = "abort";
      this.error = "";
      try {
        if (isMerge) {
          await abortMerge();
          this.toast("已中止合并，工作区已恢复");
        } else {
          const res = await rebaseAbort();
          if (res && !res.ok) throw res.message || "中止变基失败";
          this.toast("已中止变基，工作区已恢复");
        }
        this.busy = "";
        this.$emit("close");
      } catch (e) {
        this.error = typeof e === "string" ? e : (e && e.message) || String(e);
        this.busy = "";
      }
    },
    async openFolder() {
      if (this.store.repo) await openIn("folder", this.store.repo.path);
    },
  },
};
</script>
