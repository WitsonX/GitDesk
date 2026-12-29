<template>
  <div class="overlay" @mousedown.self="requestClose" @keydown.esc="requestClose">
    <div class="modal merge-modal" ref="modal" tabindex="-1">
      <div class="modal-head">
        <span class="t">{{ conflict ? "合并出现冲突" : "根据日志合并" }}</span>
        <button class="x" title="关闭" :disabled="busy" @click="requestClose">✕</button>
      </div>

      <div class="modal-body">
        <!-- 冲突处理：沿用同步弹窗的说明方式 -->
        <template v-if="conflict">
          <div class="sync-intro">
            <span class="sync-ico warn">!</span>
            <div class="sync-intro-text">
              <div class="sync-lead">{{ conflict.message }}</div>
              <div class="sync-sub">选中的改动已经放进工作区，冲突文件需要手工处理。</div>
            </div>
          </div>
          <div class="conflict-steps">
            <div class="cstep"><b>1</b><span>在编辑器里解决冲突文件中的冲突标记（<code>&lt;&lt;&lt;&lt;&lt;&lt;&lt;</code> / <code>=======</code> / <code>&gt;&gt;&gt;&gt;&gt;&gt;&gt;</code>）。</span></div>
            <div class="cstep"><b>2</b><span>把解决后的文件暂存（Stage）。</span></div>
            <div class="cstep"><b>3</b><span>{{ conflictThirdStep }}</span></div>
          </div>
          <div v-if="conflictFiles.length" class="sync-files">
            <div class="sync-files-head">冲突文件 <span class="sync-n">{{ conflictFiles.length }}</span></div>
            <div class="sync-file-list">
              <div v-for="p in conflictFiles" :key="p" class="sync-file" :title="p">{{ p }}</div>
            </div>
          </div>
          <div v-if="error" class="sync-error">{{ error }}</div>
        </template>

        <template v-else>
          <div class="ml-lead">选择一个提交合并到您的当前树：</div>

          <div class="ml-bar">
            <select class="select ml-sel" v-model="scope" :disabled="busy">
              <option value="all">所有分支</option>
              <option value="head">当前分支(HEAD)</option>
              <option v-for="b in localBranches" :key="'s:' + b.name" :value="'branch:' + b.name">{{ b.name }}</option>
            </select>
            <select class="select ml-sel" v-model="showRemotes" :disabled="busy">
              <option value="1">显示远程分支</option>
              <option value="0">隐藏远程分支</option>
            </select>
            <select class="select ml-sel" v-model="order" :disabled="busy">
              <option value="topo">层级顺序</option>
              <option value="date">按日期排序</option>
            </select>
            <span class="ml-jump">跳转到：
              <input class="input" v-model="jump" placeholder="描述 / 提交号 / 作者" :disabled="busy"
                     autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </span>
          </div>

          <div class="ml-table" :style="{ '--graph-w': graphWidth + 'px' }">
            <div class="ml-thead">
              <span>图表</span><span>描述</span><span>提交</span><span>作者</span>
            </div>
            <div class="ml-tbody" ref="tbody">
              <div class="ml-graph" :style="{ width: graphWidth + 'px' }">
                <svg :width="graphWidth" :height="svgHeight" :viewBox="'0 0 ' + graphWidth + ' ' + svgHeight">
                  <path v-for="(e, i) in graph.edges" :key="'e' + i" :d="edgePath(e)" fill="none" :stroke="e.color" stroke-width="2" />
                  <circle v-for="c in graph.commits" :key="c.hash" :cx="laneX(c.lane)" :cy="c.row * ROW_H + ROW_H / 2" :r="isHeadCommit(c) ? 4.5 : 4" :fill="isHeadCommit(c) ? 'var(--panel)' : c.color" :stroke="isHeadCommit(c) ? c.color : 'none'" :stroke-width="isHeadCommit(c) ? 3 : 0" :opacity="c.remoteOnly ? .85 : 1" />
                </svg>
              </div>
              <div class="ml-rows">
                <div class="ml-row" v-for="c in graph.commits" :key="c.hash"
                     :class="{ selected: c.hash === selected, 'remote-only': c.remoteOnly }"
                     @click="pick(c)" @dblclick="submit">
                  <span class="ml-subj" :title="c.subject">
                    <span v-for="b in badges(c)" :key="b.text" class="badge" :class="b.type">{{ b.text }}</span>
                    {{ c.subject }}
                  </span>
                  <span class="ml-hash">{{ c.short }}</span>
                  <span class="ml-author" :title="c.author + ' · ' + relDate(c.date)">{{ c.author }}</span>
                </div>
                <div v-if="!graph.commits.length" class="ml-empty">{{ loading ? "正在加载提交…" : "没有提交记录" }}</div>
              </div>
            </div>
          </div>

          <div class="ml-detail">
            <div class="ml-detail-head">
              <span>选中提交的改动</span>
              <span class="sync-n">{{ files.length }}</span>
              <span class="ml-detail-hash">{{ selectedInfo ? selectedInfo.short + " " + selectedInfo.subject : "尚未选择提交" }}</span>
            </div>
            <div class="ml-detail-body">
              <div class="ml-files">
                <div v-for="f in files" :key="f.path" class="ml-file" :class="{ sel: f.path === filePath }" :title="f.path" @click="pickFile(f.path)">{{ f.path }}</div>
                <div v-if="!files.length" class="ml-empty">选择上方某个提交查看文件改动</div>
              </div>
              <div class="ml-diff">
                <div v-for="(l, i) in diffLines" :key="i" class="ml-dline" :class="l.type"><span class="ln">{{ l.ln }}</span><span class="code">{{ l.code }}</span></div>
                <div v-if="!diffLines.length" class="ml-empty">{{ filePath ? "该文件在此提交中无差异" : "选择左侧文件查看差异" }}</div>
              </div>
            </div>
          </div>

          <div class="sync-section-title">选项</div>
          <div class="ml-opts">
            <label class="checkrow"><input type="checkbox" v-model="commitNow" :disabled="busy || squash || rebase" />立即提交合并（如果没有冲突）</label>
            <label class="checkrow"><input type="checkbox" v-model="includeLog" :disabled="busy || squash || rebase" />包括被合并提交的信息内容</label>
            <label class="checkrow"><input type="checkbox" v-model="noFf" :disabled="busy || squash || rebase" />无论是否可以快进更新都创建新的提交</label>
            <label class="checkrow"><input type="checkbox" v-model="rebase" :disabled="busy || squash" />用变基代替合并（警告：请确保您还没有推送您的变更）</label>
          </div>
          <div class="ml-squash-more">
            <button type="button" class="link-btn" :disabled="busy" @click="showSquash = !showSquash">{{ showSquash ? "收起压缩合并选项" : "仍然要压缩为一个改动？" }}</button>
            <label v-if="showSquash" class="checkrow"><input type="checkbox" v-model="squash" :disabled="busy" />压缩为一个改动（不自动提交）</label>
          </div>
          <div v-if="squash" class="sync-note amber">压缩合并不会生成合并提交，也不会保留来源分支的逐条提交历史。</div>
          <div v-if="error" class="sync-error">{{ error }}</div>
        </template>
      </div>

      <div class="modal-foot">
        <span class="meta">{{ conflict ? `来源 ${conflictSource}` : `当前分支 ${store.repo ? store.repo.branch : ""}` }}</span>
        <span class="grow"></span>
        <template v-if="conflict">
          <button type="button" class="btn" :disabled="busy" @click="openRepoFolder">打开文件夹</button>
          <button type="button" class="btn danger" :disabled="busy" @click="abort">{{ rebase ? "中止变基" : "中止合并" }}</button>
          <button type="button" class="btn primary" :disabled="busy" @click="requestClose">知道了，去解决</button>
        </template>
        <template v-else>
          <button type="button" class="btn" :disabled="busy" @click="requestClose">取消</button>
          <button type="button" class="btn primary" :disabled="busy || !selected" @click="submit">{{ busy ? "正在处理…" : "确定" }}</button>
        </template>
      </div>
    </div>
  </div>
</template>

<script>
import { invoke } from "@tauri-apps/api/core";
import { store, mergeBranch, abortMerge, rebaseAbort, openIn, fetchMergeLog } from "../store.js";
import { layoutGraph, refBadges, parseDiff, relativeDate } from "../gitutil.js";
import { confirmDialog } from "../dialog.js";

const ROW_H = 24;
const LANE_W = 11;

function errText(e) {
  return typeof e === "string" ? e : (e && e.message) || String(e);
}

export default {
  name: "MergeDialog",
  inject: ["toast"],
  emits: ["close"],
  data() {
    return {
      store,
      ROW_H,
      rows: [], curLineExists: false, loading: false,
      scope: "all", showRemotes: "1", order: "topo", jump: "",
      selected: "", files: [], filePath: "", diffLines: [],
      commitNow: true, includeLog: true, noFf: false, rebase: false, squash: false, showSquash: false,
      busy: false, error: "", conflict: null, conflictSource: "",
    };
  },
  computed: {
    graph() { return layoutGraph(this.rows, this.curLineExists); },
    graphWidth() { return Math.max(60, this.graph.maxLane * LANE_W + 30); },
    svgHeight() { return Math.max(ROW_H, (this.graph.commits.length + 1) * ROW_H); },
    localBranches() { return this.store.branches.filter((b) => b.kind === "local"); },
    selectedInfo() { return this.rows.find((c) => c.hash === this.selected) || null; },
    conflictThirdStep() {
      if (this.squash) return "手动写一条提交完成合并。";
      if (this.rebase) return "点击窗口顶部的「继续变基」完成变基；也可以在这里中止变基。";
      return "点击窗口顶部的「继续合并」完成合并；也可以在这里中止合并。";
    },
    conflictFiles() {
      return this.store.entries
        .filter((e) => e.x === "U" || e.y === "U" || (e.x === "A" && e.y === "A") || (e.x === "D" && e.y === "D"))
        .map((e) => e.path);
    },
  },
  watch: {
    scope() { this.loadLog(); },
    showRemotes() { this.loadLog(); },
    order() { this.loadLog(); },
    squash(on) { if (on) { this.rebase = false; this.noFf = false; } },
    rebase(on) { if (on) { this.squash = false; this.noFf = false; } },
    jump(val) { this.jumpTo(val); },
  },
  mounted() { this.loadLog(); },
  methods: {
    relDate(raw) { return relativeDate(raw); },
    laneX(lane) { return 14 + lane * LANE_W; },
    badges(c) { return refBadges(c.refs); },
    isHeadCommit(c) {
      return (c.refs || "").split(",").map((s) => s.trim()).some((s) => s === "HEAD" || s.startsWith("HEAD -> "));
    },
    edgePath(e) {
      const x1 = this.laneX(e.fromLane), y1 = e.fromRow * ROW_H + ROW_H / 2;
      const x2 = this.laneX(e.toLane), y2 = e.toRow * ROW_H + ROW_H / 2;
      const xp = this.laneX(e.passLane);
      const dy = y2 - y1;
      if (x1 === x2 && xp === x1) return `M ${x1} ${y1} L ${x2} ${y2}`;
      if (x1 === xp) {
        if (x2 === x1) return `M ${x1} ${y1} L ${x2} ${y2}`;
        const k = Math.min(10, dy / 2);
        return `M ${x1} ${y1} L ${x1} ${y2 - 2 * k} C ${x1} ${y2 - k}, ${x2} ${y2 - k}, ${x2} ${y2}`;
      }
      if (xp === x2) {
        const k = Math.min(10, dy / 2);
        return `M ${x1} ${y1} C ${x1} ${y1 + k}, ${xp} ${y1 + k}, ${xp} ${y1 + 2 * k} L ${xp} ${y2}`;
      }
      const k = Math.min(10, dy / 4);
      return `M ${x1} ${y1} C ${x1} ${y1 + k}, ${xp} ${y1 + k}, ${xp} ${y1 + 2 * k} L ${xp} ${y2 - 2 * k} C ${xp} ${y2 - k}, ${x2} ${y2 - k}, ${x2} ${y2}`;
    },
    async loadLog() {
      this.loading = true;
      this.error = "";
      try {
        const page = await fetchMergeLog(this.scope, this.showRemotes === "1", this.order);
        this.rows = page.commits || [];
        this.curLineExists = !!page.curLineExists;
        if (this.selected && !this.rows.some((c) => c.hash === this.selected)) {
          this.selected = ""; this.files = []; this.filePath = ""; this.diffLines = [];
        }
      } catch (e) { this.error = errText(e); }
      finally { this.loading = false; }
    },
    jumpTo(val) {
      const q = val.trim().toLowerCase();
      if (!q) return;
      const c = this.graph.commits.find((x) =>
        x.subject.toLowerCase().includes(q) || x.short.toLowerCase().includes(q) ||
        x.hash.toLowerCase().includes(q) || (x.author || "").toLowerCase().includes(q));
      if (!c) return;
      this.pick(c);
      this.$nextTick(() => {
        const el = this.$refs.tbody && this.$refs.tbody.querySelector(".ml-row.selected");
        if (el) el.scrollIntoView({ block: "center" });
      });
    },
    async pick(c) {
      if (this.selected === c.hash) return;
      this.selected = c.hash;
      this.files = []; this.filePath = ""; this.diffLines = [];
      try {
        this.files = await invoke("commit_files", { hash: c.hash });
        if (this.files.length) await this.pickFile(this.files[0].path);
      } catch (e) { this.error = errText(e); }
    },
    async pickFile(path) {
      this.filePath = path;
      try {
        const text = await invoke("commit_diff", { hash: this.selected, path });
        this.diffLines = parseDiff(text);
      } catch (e) { this.diffLines = []; this.error = errText(e); }
    },
    requestClose() {
      if (this.busy) return;
      this.$emit("close");
    },
    async submit() {
      if (this.busy) return;
      if (!this.selected) { this.error = "请先在日志里选择一个提交"; return; }
      this.error = "";
      this.busy = true;
      try {
        const res = await mergeBranch(this.selected, {
          noFf: this.noFf,
          squash: this.squash,
          noCommit: !this.commitNow && !this.squash,
          includeLog: this.includeLog,
          rebase: this.rebase,
        });
        if (res && res.code === "conflict") {
          this.conflict = res;
          this.conflictSource = this.selectedInfo ? this.selectedInfo.short : this.selected.slice(0, 7);
          return;
        }
        if (!res || !res.ok) { this.error = (res && res.message) || "操作失败"; return; }
        this.toast(res.message || "完成");
        this.$emit("close");
      } catch (e) { this.error = errText(e); }
      finally { this.busy = false; }
    },
    async openRepoFolder() {
      if (this.store.repo) await openIn("folder", this.store.repo.path);
    },
    async abort() {
      if (this.busy) return;
      const ok = await confirmDialog(`中止${this.rebase ? "变基" : "合并"}将回到操作前的状态，确定中止？`);
      if (!ok) return;
      this.busy = true;
      try {
        if (this.rebase) await rebaseAbort(); else await abortMerge();
        this.toast(`已中止${this.rebase ? "变基" : "合并"}，工作区已恢复`);
        this.$emit("close");
      } catch (e) { this.error = errText(e); }
      finally { this.busy = false; }
    },
  },
};
</script>
