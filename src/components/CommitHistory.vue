<template>
  <div class="history" tabindex="-1" @pointerdown="focusSelf">
    <div class="pane-head">
      <span class="tab active">历史</span>
      <span class="hfilter">
        <span class="fl-btn" @click="openFilter($event, 'scope')">{{ scopeLabel }}
          <svg width="9" height="9" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true"><path d="M1 2.5h8L5 8.2z" /></svg>
        </span>
        <span class="fl-btn" @click="openFilter($event, 'remotes')">{{ store.historyFilter.showRemotes ? "显示远程分支" : "隐藏远程分支" }}
          <svg width="9" height="9" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true"><path d="M1 2.5h8L5 8.2z" /></svg>
        </span>
        <span class="fl-btn" @click="openFilter($event, 'order')">{{ store.historyFilter.order === "date" ? "按日期排序" : "层级顺序" }}
          <svg width="9" height="9" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true"><path d="M1 2.5h8L5 8.2z" /></svg>
        </span>
      </span>
      <span v-if="store.historyFilter.hashes && store.historyFilter.hashes.length" class="file-filter-chip strong" data-tip="点击清除筛选，返回完整历史" @click="setHistoryFilter({ hashes: null })">
        <span class="ffc-path">选中的 {{ store.historyFilter.hashes.length }} 个提交</span>
        <span class="ffc-x">✕</span>
      </span>
      <span v-if="store.historyFilter.file" class="file-filter-chip strong" :data-tip="'文件：' + store.historyFilter.file + '\n点击清除筛选，返回完整历史'" @click="setHistoryFilter({ file: null })">
        <span class="ffc-path">文件：{{ store.historyFilter.file }}</span>
        <span class="ffc-x">✕</span>
      </span>
      <span class="meta">{{ store.repo ? store.repo.branch : "" }} · {{ store.commitsHasMore ? "已加载" : "共" }} {{ store.commits.length }} 次提交</span>
    </div>
    <div class="history-body" ref="historyBody" v-if="store.repo" @scroll="onHistoryScroll">
      <div class="graph-col" v-if="!hideGraph" :style="{ width: svgWidth + 'px' }">
        <svg :width="svgWidth" :height="(graph.commits.length + 1) * rowH" :viewBox="'0 0 ' + svgWidth + ' ' + (graph.commits.length + 1) * rowH">
          <path v-if="graph.commits.length" :d="uncommittedEdge" fill="none" stroke="#9aa1ad" stroke-width="2" />
          <circle :cx="laneX(0)" :cy="rowH / 2" r="5" fill="var(--panel)" stroke="#9aa1ad" stroke-width="2" />
          <path v-for="(e, i) in graph.edges" :key="'e' + i" :d="edgePath(e)" fill="none" :stroke="e.color" stroke-width="2" />
          <circle v-for="c in graph.commits" :key="c.hash" :cx="laneX(c.lane)" :cy="(c.row + 1) * rowH + rowH / 2" :r="isHeadCommit(c) ? 4.5 : 4" :fill="isHeadCommit(c) ? 'var(--panel)' : c.color" :stroke="isHeadCommit(c) ? c.color : 'none'" :stroke-width="isHeadCommit(c) ? 3 : 0" :opacity="c.remoteOnly ? 0.5 : 1" />
        </svg>
      </div>
      <div class="commits" :class="{ 'no-graph': hideGraph }">
        <div class="crow uncommitted" :class="{ selected: !store.selectedCommit }" @click="clearCommit">
          <span class="cmsg">未提交的更改<span class="badge chg" v-if="badgeReady && store.repo.changes">{{ store.repo.changes }} 个变更</span><span v-else-if="badgeReady" class="badge none">无变更</span></span>
        </div>
        <div class="crow" v-for="(c, i) in graph.commits" :key="c.hash" :class="{ selected: c.hash === store.selectedCommit, 'head-off': i > 0 && isHeadCommit(c), 'remote-only': c.remoteOnly }" @click="selectCommit(c.hash)" @dblclick="requestCheckout(c)" @contextmenu.prevent.stop="openCommitMenu(c, $event)">
          <span class="cmsg">
            <span v-for="b in badges(c)" :key="b.text" class="badge" :class="b.type">{{ b.text }}</span>
            <span class="subj">{{ c.subject }}</span>
          </span>
          <span class="cauthor">{{ c.author }}</span>
          <span class="cdate">{{ relDate(c.date) }}</span>
          <span class="chash" @click.stop="copyHash(c.hash)" @dblclick.stop>{{ c.short }}</span>
        </div>
        <div class="more" v-if="store.commitsLoading && store.commits.length">正在加载更多提交…</div>
        <div class="empty loading" v-if="store.commitsLoading && !store.commits.length">正在加载…</div>
        <div class="empty" v-if="!store.commitsLoading && !graph.commits.length">暂无提交记录</div>
      </div>
    </div>
    <div class="empty" v-else>暂无提交记录</div>
    <div v-if="menu" class="ctx-menu commit-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop @contextmenu.prevent>
      <template v-for="(it, i) in menu.items" :key="i">
        <div v-if="it.sep" class="ctx-sep"></div>
        <div v-else class="ctx-item" :class="{ danger: it.danger }" @click="runMenuItem(it)">{{ it.label }}</div>
      </template>
    </div>
    <div v-if="fMenu" class="ctx-menu file-menu" :style="{ left: fMenu.x + 'px', top: fMenu.y + 'px' }" @mousedown.stop @contextmenu.prevent>
      <template v-if="fMenu.kind === 'scope'">
        <div v-for="opt in scopeOptions" :key="opt.key" class="ctx-check" @click="pickScope(opt.key)">
          <svg class="tick" :class="{ on: isScope(opt.key) }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ opt.label }}
        </div>
        <div v-for="b in localBranches" :key="b.name" class="ctx-check" @click="pickScope('branch:' + b.name)">
          <svg class="tick" :class="{ on: store.historyFilter.scope === 'branch:' + b.name }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>{{ b.name }}
        </div>
      </template>
      <template v-else-if="fMenu.kind === 'remotes'">
        <div class="ctx-check" @click="applyFilter({ showRemotes: true })">
          <svg class="tick" :class="{ on: store.historyFilter.showRemotes }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>显示远程分支
        </div>
        <div class="ctx-check" @click="applyFilter({ showRemotes: false })">
          <svg class="tick" :class="{ on: !store.historyFilter.showRemotes }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>隐藏远程分支
        </div>
      </template>
      <template v-else>
        <div class="ctx-check" @click="applyFilter({ order: 'date' })">
          <svg class="tick" :class="{ on: store.historyFilter.order === 'date' }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>按日期排序
        </div>
        <div class="ctx-check" @click="applyFilter({ order: 'topo' })">
          <svg class="tick" :class="{ on: store.historyFilter.order === 'topo' }" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7" /></svg>层级顺序
        </div>
      </template>
    </div>
    <CommitActionDialog v-if="dialog" :kind="dialog.kind" :commit="dialog.commit" :branch="store.repo ? store.repo.branch : ''" @close="dialog = null" />
  </div>
</template>

<script>
import { store, sameRepoPath, selectCommit, clearCommit, createPatch, setHistoryFilter, loadMoreCommits } from "../store.js";
import { layoutGraph, refBadges, relativeDate } from "../gitutil.js";
import { copyText } from "../clipboard.js";
import { pickFolder } from "../dialog.js";
import CommitActionDialog from "../screens/CommitActionDialog.vue";

const ROW_H = 28;
const LANE_W = 11;

function errText(e) {
  return typeof e === "string" ? e : (e && e.message) || String(e);
}

export default {
  name: "CommitHistory",
  components: { CommitActionDialog },
  inject: ["toast"],
  data() {
    return {
      store,
      rowH: ROW_H,
      menu: null,
      fMenu: null,
      dialog: null,
      scopeOptions: [
        { key: "all", label: "所有分支" },
        { key: "head", label: "当前分支(HEAD)" },
      ],
    };
  },
  watch: {
    "store.repo.path"() { this.menu = null; this.fMenu = null; this.dialog = null; },
    "store.selectedCommit"() {
      // 侧边栏/搜索等外部来源选中提交时，把选中行滚动到可见
      this.$nextTick(() => {
        const el = this.$el.querySelector(".crow.selected");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
    "store.commits.length"() {
      this.$nextTick(() => {
        const el = this.$refs.historyBody;
        if (el) this.maybeLoadMore(el);
      });
    },
  },
  mounted() {
    window.addEventListener("keydown", this.onGlobalKey);
    window.addEventListener("mousedown", this.onGlobalMouseDown);
  },
  beforeUnmount() {
    window.removeEventListener("keydown", this.onGlobalKey);
    window.removeEventListener("mousedown", this.onGlobalMouseDown);
  },
  computed: {
    graph() { return layoutGraph(this.store.commits, this.store.commitsCurLine); },
    hideGraph() {
      // 搜索/文件筛选得到的是不连续的提交子集，父提交关系缺失会连出杂乱的斜线
      return !!(this.store.historyFilter.file || (this.store.historyFilter.hashes && this.store.historyFilter.hashes.length));
    },
    // 切换仓库时 store.repo 仍是上一个仓库，待提交数尚未算出前先不显示徽标，避免张冠李戴。
    badgeReady() { return !(this.store.pendingRepo && !sameRepoPath(this.store.pendingRepo, this.store.repo && this.store.repo.path)); },
    localBranches() { return this.store.branches.filter((b) => b.kind === "local"); },
    scopeLabel() {
      const s = this.store.historyFilter.scope;
      if (s === "all") return "所有分支";
      if (s === "current" || s === "head") return "当前分支(HEAD)";
      if (s.startsWith("branch:")) return s.slice(7);
      if (s.startsWith("remote:")) return s.slice(7);
      return s;
    },
    svgWidth() { return Math.max(60, this.graph.maxLane * LANE_W + 30); },
    uncommittedEdge() {
      if (!this.graph.commits.length) return "";
      if (this.store.commitsCurLine) {
        // HEAD 之上最左泳道用灰线连到顶部，在 HEAD 点接上当前分支线（Sourcetree 同款）
        const tip = this.graph.commits.findIndex((c) => c.curLine);
        const y2 = tip === -1 ? (this.graph.commits.length + 1) * ROW_H : (tip + 1) * ROW_H + ROW_H / 2;
        return this.routePath(this.laneX(0), ROW_H / 2, this.laneX(0), y2);
      }
      const target = this.graph.commits[0].lane;
      return this.routePath(this.laneX(0), ROW_H / 2, this.laneX(target), ROW_H * 1.5);
    },
  },
  methods: {
    selectCommit,
    clearCommit,
    setHistoryFilter,
    isScope(key) {
      const s = this.store.historyFilter.scope;
      return s === key || (key === "head" && s === "current");
    },
    laneX(lane) { return 14 + lane * LANE_W; },
    focusSelf(e) {
      const t = e.target;
      if (t && t.closest && t.closest("input, textarea, select, button, [contenteditable]")) return;
      this.$el.focus({ preventScroll: true });
    },
    moveSel(delta) {
      const hashes = [null, ...this.graph.commits.map((c) => c.hash)];
      const cur = hashes.indexOf(this.store.selectedCommit);
      const next = cur < 0
        ? 0
        : Math.max(0, Math.min(hashes.length - 1, cur + delta));
      if (next === cur) return;
      if (hashes[next] === null) clearCommit();
      else selectCommit(hashes[next]);
      this.$nextTick(() => {
        const el = this.$el.querySelector(".crow.selected");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
    onGlobalKey(e) {
      if (e.key === "Escape" && (this.menu || this.fMenu)) { this.menu = null; this.fMenu = null; return; }
      if (document.activeElement !== this.$el) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        this.moveSel(e.key === "ArrowDown" ? 1 : -1);
      }
    },
    onGlobalMouseDown(e) {
      if (!this.menu && !this.fMenu) return;
      const t = e.target;
      if (t && t.closest && t.closest(".ctx-menu, .fl-btn")) return;
      this.menu = null;
      this.fMenu = null;
    },
    closeMenus() { this.menu = null; this.fMenu = null; },
    onHistoryScroll(e) {
      this.closeMenus();
      this.maybeLoadMore(e.target);
    },
    maybeLoadMore(el) {
      if (el && el.scrollHeight - el.scrollTop - el.clientHeight < 400) loadMoreCommits();
    },
    openFilter(e, kind) {
      e.stopPropagation();
      if (this.fMenu && this.fMenu.kind === kind) { this.fMenu = null; return; }
      this.menu = null;
      const r = e.currentTarget.getBoundingClientRect();
      const w = kind === "scope" ? 180 : 150;
      const h = kind === "scope" ? 30 * (2 + this.localBranches.length) + 10 : 72;
      this.fMenu = {
        kind,
        x: Math.max(6, Math.min(r.left, window.innerWidth - w - 8)),
        y: Math.max(6, Math.min(r.bottom + 4, window.innerHeight - h - 8)),
      };
    },
    pickScope(key) {
      this.fMenu = null;
      setHistoryFilter({ scope: key });
    },
    applyFilter(patch) {
      this.fMenu = null;
      setHistoryFilter(patch);
    },
    openCommitMenu(c, e) {
      const items = [
        { label: "检出…", act: () => this.requestCheckout(c) },
        { label: "创建分支…", act: () => this.openDialog("branch", c) },
        { label: "标签…", act: () => this.openDialog("tag", c) },
        { label: "创建补丁…", act: () => this.makePatch(c) },
        { sep: true },
        { label: "重置当前分支到这次提交…", danger: true, act: () => this.openDialog("reset", c) },
        { label: "提交回滚", act: () => this.openDialog("revert", c) },
        { label: "遴选", act: () => this.openDialog("cherrypick", c) },
        { sep: true },
        { label: "复制 SHA-1", act: () => this.copyFullHash(c) },
        { label: "复制提交说明", act: () => this.copySubject(c) },
      ];
      const w = 204;
      const h = items.reduce((n, it) => n + (it.sep ? 9 : 30), 0) + 10;
      this.menu = {
        items,
        x: Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8)),
        y: Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8)),
      };
    },
    runMenuItem(it) {
      this.menu = null;
      it.act();
    },
    openDialog(kind, c) {
      this.menu = null;
      this.dialog = { kind, commit: { hash: c.hash, short: c.short, subject: c.subject } };
    },
    isHeadCommit(c) {
      const parts = (c.refs || "").split(",").map((s) => s.trim());
      return parts.some((s) => s === "HEAD" || s.startsWith("HEAD -> "));
    },
    requestCheckout(c) {
      if (this.isHeadCommit(c)) { this.toast("当前工作区已在该提交上"); return; }
      this.openDialog("checkout", c);
    },
    async copyFullHash(c) {
      const ok = await copyText(c.hash);
      this.toast(ok ? "已复制 SHA-1" : "复制失败");
    },
    async copySubject(c) {
      const ok = await copyText(c.subject);
      this.toast(ok ? "已复制提交说明" : "复制失败");
    },
    async makePatch(c) {
      try {
        const dir = await pickFolder("选择补丁保存位置");
        if (!dir) return;
        const path = await createPatch(c.hash, dir);
        this.toast("补丁已保存：" + path);
      } catch (e) { this.toast(errText(e)); }
    },
    relDate(raw) { return relativeDate(raw); },
    async copyHash(hash) {
      try {
        await copyText(hash);
        this.toast("已复制 " + hash.slice(0, 7));
      } catch (e) { this.toast("复制失败"); }
    },
    badges(c) {
      const list = refBadges(c.refs);
      if (store.repo && this.isHeadCommit(c)) {
        if (store.repo.behind > 0) {
          list.push({ type: "behind", text: "落后" + store.repo.behind + "个版本" });
        }
        if (store.repo.ahead > 0) {
          list.push({ type: "ahead", text: "超前" + store.repo.ahead + "个版本" });
        }
      }
      return list;
    },
    routePath(x1, y1, x2, y2) {
      if (x1 === x2) return `M ${x1} ${y1} L ${x2} ${y2}`;
      const k = Math.min(10, (y2 - y1) / 2);
      return `M ${x1} ${y1} C ${x1} ${y1 + k}, ${x2} ${y1 + k}, ${x2} ${y1 + 2 * k} L ${x2} ${y2}`;
    },
    edgePath(e) {
      const x1 = this.laneX(e.fromLane), y1 = (e.fromRow + 1) * ROW_H + ROW_H / 2;
      const x2 = this.laneX(e.toLane), y2 = (e.toRow + 1) * ROW_H + ROW_H / 2;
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
  },
};
</script>