<template>
  <div class="history" tabindex="-1" @pointerdown="focusSelf">
    <div class="pane-head">
      <span class="tab active">历史</span>
      <span class="meta">{{ store.repo ? store.repo.branch : "" }} · 共 {{ store.commits.length }} 次提交</span>
    </div>
    <div class="history-body" v-if="store.repo">
      <div class="graph-col" :style="{ width: svgWidth + 'px' }">
        <svg :width="svgWidth" :height="(graph.commits.length + 1) * rowH" :viewBox="'0 0 ' + svgWidth + ' ' + (graph.commits.length + 1) * rowH">
          <path v-if="graph.commits.length" :d="uncommittedEdge" fill="none" stroke="#9aa1ad" stroke-width="2" />
          <circle :cx="laneX(0)" :cy="rowH / 2" r="5" fill="var(--panel)" stroke="#9aa1ad" stroke-width="2" />
          <path v-for="(e, i) in graph.edges" :key="'e' + i" :d="edgePath(e)" fill="none" :stroke="e.color" stroke-width="2" />
          <circle v-for="c in graph.commits" :key="c.hash" :cx="laneX(c.lane)" :cy="(c.row + 1) * rowH + rowH / 2" :r="c.row === 0 ? 5 : 4" :fill="laneColor(c.lane)" :stroke="c.row === 0 ? '#fff' : 'none'" :stroke-width="c.row === 0 ? 2 : 0" />
        </svg>
      </div>
      <div class="commits">
        <div class="crow uncommitted" :class="{ selected: !store.selectedCommit }" @click="clearCommit">
          <span class="cmsg">未提交的更改<span class="badge amber" v-if="store.repo.changes">{{ store.repo.changes }} 个变更</span><span v-else class="badge none">无变更</span></span>
        </div>
        <div class="crow" v-for="c in graph.commits" :key="c.hash" :class="{ selected: c.hash === store.selectedCommit }" @click="selectCommit(c.hash)">
          <span class="cmsg">
            <span v-for="b in badges(c)" :key="b.text" class="badge" :class="b.type">{{ b.text }}</span>
            <span class="subj">{{ c.subject }}</span>
          </span>
          <span class="cauthor">{{ c.author }}</span>
          <span class="cdate">{{ relDate(c.date) }}</span>
          <span class="chash" @click.stop="copyHash(c.hash)">{{ c.short }}</span>
        </div>
        <div class="empty" v-if="!graph.commits.length">暂无提交记录</div>
      </div>
    </div>
    <div class="empty" v-else>暂无提交记录</div>
  </div>
</template>

<script>
import { store, selectCommit, clearCommit } from "../store.js";
import { layoutGraph, laneColor, refBadges, relativeDate } from "../gitutil.js";
import { copyText } from "../clipboard.js";

const ROW_H = 28;

export default {
  name: "CommitHistory",
  inject: ["toast"],
  data() {
    return { store, rowH: ROW_H };
  },
  mounted() {
    window.addEventListener("keydown", this.onGlobalKey);
  },
  beforeUnmount() {
    window.removeEventListener("keydown", this.onGlobalKey);
  },
  computed: {
    graph() { return layoutGraph(this.store.commits); },
    svgWidth() { return Math.max(74, this.graph.maxLane * 18 + 40); },
    uncommittedEdge() {
      if (!this.graph.commits.length) return "";
      const head = this.graph.commits[0];
      const x1 = this.laneX(0), y1 = ROW_H / 2, x2 = this.laneX(head.lane), y2 = ROW_H * 1.5;
      if (x1 === x2) return `M ${x1} ${y1} L ${x2} ${y2}`;
      const my = (y1 + y2) / 2;
      return `M ${x1} ${y1} C ${x1} ${my}, ${x2} ${my}, ${x2} ${y2}`;
    },
  },
  methods: {
    selectCommit,
    clearCommit,
    laneColor,
    laneX(lane) { return 20 + lane * 18; },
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
      if (document.activeElement !== this.$el) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        this.moveSel(e.key === "ArrowDown" ? 1 : -1);
      }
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
      const parts = (c.refs || "").split(",").map((s) => s.trim());
      const isHead = parts.some((s) => s === "HEAD" || s.startsWith("HEAD -> "));
      if (store.repo && store.repo.ahead > 0 && isHead) {
        list.push({ type: "ahead", text: "超前" + store.repo.ahead + "个版本" });
      }
      return list;
    },
    edgePath(e) {
      const x1 = this.laneX(e.fromLane), y1 = (e.fromRow + 1) * ROW_H + ROW_H / 2;
      const x2 = this.laneX(e.toLane), y2 = (e.toRow + 1) * ROW_H + ROW_H / 2;
      if (x1 === x2) return `M ${x1} ${y1} L ${x2} ${y2}`;
      const my = (y1 + y2) / 2;
      return `M ${x1} ${y1} C ${x1} ${my}, ${x2} ${my}, ${x2} ${y2}`;
    },
  },
};
</script>