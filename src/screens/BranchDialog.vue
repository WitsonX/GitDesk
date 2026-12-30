<template>
  <div class="overlay" @mousedown.self="requestClose" @keydown.esc="requestClose">
    <div class="modal branch-modal bd-modal" ref="modal" tabindex="-1">
      <div class="modal-head">
        <span class="t">{{ tab === "create" ? "新建分支" : "删除分支" }}</span>
        <span class="bd-head-grow"></span>
        <div class="bd-tabs">
          <button type="button" :class="{ active: tab === 'create' }" :disabled="busy" @click="switchTab('create')"
                  title="基于当前提交或指定的提交 / 分支 / 标签创建新分支">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="9" r="2" /><path d="M6 7v10M18 11c0 4-5 2-10 6" /></svg>
            新建分支
          </button>
          <button type="button" class="del" :class="{ active: tab === 'delete' }" :disabled="busy" @click="switchTab('delete')"
                  title="删除本地或远端分支">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9" /><path d="M8 12h8" /></svg>
            删除分支
          </button>
        </div>
        <button class="x" title="关闭" :disabled="busy" @click="requestClose">✕</button>
      </div>

      <div class="modal-body" v-if="tab === 'create'">
        <div class="sync-intro">
          <span class="sync-ico info">＋</span>
          <div class="sync-intro-text">
            <div class="sync-lead">在当前提交或指定的提交上拉出一个新分支。</div>
            <div class="sync-sub">创建后可以在左侧「分支」里找到它，也可以直接切换过去开始工作。</div>
          </div>
        </div>

        <div class="field">
          <label for="branch-name">分支名 <span class="req">*</span></label>
          <input id="branch-name" ref="first" class="input mono" v-model="name"
                 placeholder="如 feature/login" :disabled="busy"
                 autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
                 @keydown.enter.prevent="submit" />
          <div class="field-hint">不能含空格、<code>~ ^ : ? * [ \</code> 等字符，也不能与已有分支重名。</div>
        </div>

        <div class="field">
          <label for="branch-base">基于</label>
          <select id="branch-base" class="select" v-model="base" :disabled="busy">
            <option value="HEAD">当前提交 · {{ headLabel }}</option>
            <option v-if="selectedCommit" :value="selectedCommit.hash">选中的提交 · {{ selectedCommit.short }} {{ selectedCommit.subject }}</option>
            <optgroup label="本地分支" v-if="localBranches.length">
              <option v-for="b in localBranches" :key="'l:' + b.name" :value="b.name">{{ b.name }} · {{ shortHash(b.hash) }}</option>
            </optgroup>
            <optgroup label="远端分支" v-if="remoteBranches.length">
              <option v-for="b in remoteBranches" :key="'r:' + b.name" :value="b.name">{{ b.name }} · {{ shortHash(b.hash) }}</option>
            </optgroup>
            <optgroup label="标签" v-if="store.tags.length">
              <option v-for="t in store.tags" :key="'t:' + t" :value="t">{{ t }}</option>
            </optgroup>
          </select>
          <div class="field-hint">默认是当前 HEAD；也可以从其它分支、标签或历史里选中的提交开始。</div>
        </div>

        <div class="sync-section-title">选项</div>
        <label class="opt-row bm-opt" :class="{ on: checkout }">
          <input type="checkbox" v-model="checkout" :disabled="busy" />
          <span>
            <span class="o-t">创建后切换到新分支</span>
            <span class="o-d">相当于 git checkout -b；工作区有未提交改动时可能切换失败。</span>
          </span>
        </label>

        <div v-if="error" class="sync-error">{{ error }}</div>
      </div>

      <div class="modal-body bd-body" v-else>
        <div class="bd-lead">选择您想要删除的分支：</div>
        <div class="bd-table">
          <div class="bd-row bd-thead"><span></span><span>分支名称</span><span>类型</span></div>
          <div class="bd-scroll">
            <label class="bd-row bd-item" v-for="b in rows" :key="b.kind + ':' + b.name"
                   :class="{ sel: isSel(b), disabled: b.current }" :title="rowTip(b)">
              <input type="checkbox" :checked="isSel(b)" :disabled="busy || b.current" @change="toggle(b)" />
              <span class="bd-name">{{ b.name }}</span>
              <span class="bd-kind">{{ b.kind === "local" ? "本地" : "远端" }}</span>
            </label>
            <div class="bd-empty" v-if="!rows.length">（没有分支）</div>
          </div>
        </div>

        <label class="bd-force" :class="{ on: force }">
          <input type="checkbox" v-model="force" :disabled="busy" />
          <span>
            忽略合并状态强行删除
            <span class="bd-force-d">未完全合并的本地分支也会删除，其独有提交可能丢失。</span>
          </span>
        </label>
        <div class="bd-warn" v-if="selectedRemotes.length">
          将从远端服务器删除 {{ selectedRemotes.length }} 个远端分支，需要推送权限，且不可撤销。
        </div>
        <div v-if="error" class="sync-error">{{ error }}</div>
      </div>

      <div class="modal-foot">
        <span class="meta">{{ tab === "create" ? "当前分支 " + currentBranch : footHint }}</span>
        <span class="grow"></span>
        <button type="button" class="btn" :disabled="busy" @click="requestClose">取消</button>
        <button type="button" class="btn primary" v-if="tab === 'create'" :disabled="busy" @click="submit">{{ busy ? "正在创建…" : "创建分支" }}</button>
        <button type="button" class="btn danger" v-else :disabled="busy || !selected.length" @click="remove">
          {{ busy ? "正在删除…" : "删除分支" + (selected.length ? "（" + selected.length + "）" : "") }}
        </button>
      </div>
    </div>
  </div>
</template>

<script>
import { store, createBranchAt, deleteBranches, loadTags } from "../store.js";

export default {
  name: "BranchDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    const prompt = typeof store.branchPrompt === "object" && store.branchPrompt ? store.branchPrompt : {};
    return {
      store,
      tab: prompt.tab === "delete" ? "delete" : "create",
      name: "",
      base: "HEAD",
      checkout: true,
      selected: prompt.preselect ? [prompt.preselect] : [],
      force: false,
      busy: false,
      error: "",
    };
  },
  computed: {
    currentBranch() { return this.store.repo ? this.store.repo.branch : ""; },
    localBranches() {
      return this.store.branches.filter((b) => b.kind === "local" && b.name !== this.currentBranch);
    },
    remoteBranches() { return this.store.branches.filter((b) => b.kind === "remote"); },
    rows() {
      return [...this.store.branches].sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }));
    },
    selectedRemotes() {
      return this.rows.filter((b) => b.kind === "remote" && this.isSel(b));
    },
    footHint() {
      if (!this.selected.length) return "未选择分支";
      const l = this.rows.filter((b) => b.kind === "local" && this.isSel(b)).length;
      const r = this.selectedRemotes.length;
      return `已选择 ${l} 个本地分支、${r} 个远端分支`;
    },
    selectedCommit() {
      return this.store.selectedCommit
        ? this.store.commits.find((c) => c.hash === this.store.selectedCommit) || null
        : null;
    },
    headLabel() {
      const c = this.store.commits[0];
      return c ? `${c.short} ${c.subject}` : "HEAD";
    },
  },
  mounted() {
    // 新建分支下拉里要显示标签，标签已改为懒加载，打开弹窗时确保就绪
    loadTags();
    // 右键预选的分支可能已被外部工具删掉，或是当前分支，先清掉无效项
    this.selected = this.selected.filter((k) => {
      const b = this.rows.find((x) => this.keyOf(x) === k);
      return b && !b.current;
    });
    this.$nextTick(() => { if (this.tab === "create" && this.$refs.first) this.$refs.first.focus(); });
  },
  methods: {
    shortHash(h) { return (h || "").slice(0, 7); },
    keyOf(b) { return b.kind + ":" + b.name; },
    isSel(b) { return this.selected.includes(this.keyOf(b)); },
    toggle(b) {
      const k = this.keyOf(b);
      if (b.current || this.busy) return;
      this.selected = this.selected.includes(k) ? this.selected.filter((x) => x !== k) : [...this.selected, k];
      this.error = "";
    },
    rowTip(b) {
      if (b.current) return "当前分支，不能删除；请先切换到其它分支";
      return `${b.kind === "local" ? "本地分支" : "远端分支"} ${b.name}\n${b.kind === "remote" ? "删除会同时删除远端服务器上的分支" : "删除本地引用，不影响远端"}`;
    },
    switchTab(tab) {
      if (this.busy) return;
      this.tab = tab;
      this.error = "";
      if (tab === "create") this.$nextTick(() => { if (this.$refs.first) this.$refs.first.focus(); });
    },
    requestClose() {
      if (this.busy) return;
      this.$emit("close");
    },
    async submit() {
      if (this.busy) return;
      const n = this.name.trim();
      if (!n) { this.error = "请填写分支名"; return; }
      this.error = "";
      this.busy = true;
      try {
        await createBranchAt(n, this.base || "HEAD", this.checkout);
        this.toast(this.checkout ? `已创建并切换到分支「${n}」` : `已创建分支「${n}」`);
        this.$emit("close");
      } catch (e) {
        this.error = typeof e === "string" ? e : (e && e.message) || String(e);
      } finally { this.busy = false; }
    },
    async remove() {
      if (this.busy || !this.selected.length) return;
      this.error = "";
      const refs = this.rows.filter((b) => this.isSel(b)).map((b) => ({ name: b.name, kind: b.kind }));
      this.busy = true;
      try {
        const res = await deleteBranches(refs, this.force);
        if (res && res.ok) {
          this.toast(res.message || "已删除分支");
          this.$emit("close");
          return;
        }
        if (res && res.needsAuth) {
          // 登录弹窗重试成功后 syncRequest 已刷新分支列表，检查实际结果避免误报
          const still = refs.filter((r) => this.store.branches.some((b) => b.name === r.name && b.kind === r.kind));
          if (still.length < refs.length) {
            this.toast("已删除分支");
            this.$emit("close");
            return;
          }
          this.error = "删除远端分支需要登录，请在弹出的窗口输入账号密码后重试";
          return;
        }
        this.error = (res && res.message) || "删除分支失败";
      } catch (e) {
        this.error = typeof e === "string" ? e : (e && e.message) || String(e);
      } finally { this.busy = false; }
    },
  },
};
</script>
