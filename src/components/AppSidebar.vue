<template>
  <div class="sidebar" :class="{ 'drop-target': dragOver, 'tree-dragging': !!dragItem }" ref="root" tabindex="-1" @pointerdown="focusSelf" @scroll="menu = null; tip = null">
    <div class="side-title">仓库
      <span class="title-actions">
        <span class="add add-drop" title="操作" @click="openAddMenu($event)">
          <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/></svg>
        </span>
      </span>
    </div>
    <div class="repo-tree" :class="{ 'drop-root': dropTarget && dropTarget.pos === 'end' }" ref="tree"
         @contextmenu.self.prevent="openMenu($event, { kind: 'blank' })">
      <template v-for="row in treeRows" :key="row.key">
        <div v-if="row.kind === 'folder'" class="rgroup rfolder" :class="rowClasses(row)" :style="{ paddingLeft: (row.depth * 16 + 16) + 'px' }"
             :data-row-key="row.key"
             @pointerdown="onRowPointerDown($event, { kind: 'folder', id: row.id })" @click="onRowClick(toggleFolder, row.id)"
             @contextmenu.prevent.stop="openMenu($event, { kind: 'folder', f: row.f })">
          <span class="tw" :style="{ left: (row.depth * 16) + 'px' }">
            <svg class="chev" :class="{ open: row.open }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 6l6 6-6 6" />
            </svg>
          </span>
          <svg v-if="store.display.icon" class="folder-ico" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
          <input v-if="isEditing('f', row.id)" class="inline-rename" v-model="editing.value" @click.stop @dblclick.stop @mousedown.stop @pointerdown.stop
                 @keydown.enter.stop="commitEdit" @keydown.esc.stop="cancelEdit" @blur="commitEdit" />
          <span v-else class="gname" :style="colorStyle(row.key)">{{ row.name }}</span>
          <span v-if="folderHasNum(row)" class="rnum">
            <span v-if="store.display.ahead && folderAhead(row)" class="cnt up" @mouseenter="showTip($event, '待推送合计（所有子仓库）')" @mouseleave="tip = null">{{ folderAhead(row) }}↑</span>
            <span v-if="store.display.behind && folderBehind(row)" class="cnt down" @mouseenter="showTip($event, '待拉取合计（所有子仓库，基于上次检查远端）')" @mouseleave="tip = null">{{ folderBehind(row) }}↓</span>
            <span v-if="store.display.changes && folderChanges(row)" class="chg-badge" @mouseenter="showTip($event, '待提交合计（所有子仓库）')" @mouseleave="tip = null">{{ folderChanges(row) }}</span>
          </span>
          <span v-else-if="row.count != null" class="gcount">{{ row.count }}</span>
        </div>
        <div v-else-if="row.kind === 'fempty'" class="fempty" :style="{ paddingLeft: (row.depth * 16 + (store.display.icon ? 35 : 16)) + 'px' }">未找到 Git 仓库</div>
        <div v-else-if="row.kind === 'group'" class="rgroup" :class="rowClasses(row)" :style="{ paddingLeft: (row.depth * 16 + 16) + 'px' }"
             :data-row-key="row.key"
             @pointerdown="onRowPointerDown($event, { kind: 'group', id: row.id })" @click="onRowClick(toggle, row.id)"
             @contextmenu.prevent.stop="openMenu($event, { kind: 'group', g: row.g })">
          <span class="tw" :style="{ left: (row.depth * 16) + 'px' }">
            <svg class="chev" :class="{ open: row.open }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 6l6 6-6 6" />
            </svg>
          </span>
          <svg v-if="store.display.icon" class="grp-ico" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l9 5-9 5-9-5 9-5z" /><path d="M3 13l9 5 9-5" /></svg>
          <input v-if="isEditing('g', row.id)" class="inline-rename" v-model="editing.value" @click.stop @dblclick.stop @mousedown.stop @pointerdown.stop
                 @keydown.enter.stop="commitEdit" @keydown.esc.stop="cancelEdit" @blur="commitEdit" />
          <span v-else class="gname" :style="colorStyle(row.key)">{{ row.name }}</span>
          <span class="gcount">{{ row.count }}</span>
        </div>
        <div v-else class="repo" :class="[rowClasses(row), { 'two-line': store.display.branch, 'has-icon': store.display.icon || !!busyKind(row.r) }]" :style="{ paddingLeft: (row.depth * 16 + 16) + 'px' }"
             :data-row-key="row.key"
             @pointerdown="onRowPointerDown($event, row.child ? null : { kind: 'repo', path: row.r.path })" @click="onRowClick(switchRepo, row.r)"
             @contextmenu.prevent.stop="openMenu($event, { kind: 'repo', r: row.r, child: row.child })">
          <input v-if="isEditing('r', row.r.path)" class="inline-rename" v-model="editing.value" @click.stop @dblclick.stop @mousedown.stop @pointerdown.stop
                 @keydown.enter.stop="commitEdit" @keydown.esc.stop="cancelEdit" @blur="commitEdit" />
          <template v-else>
            <span v-if="busyKind(row.r) === 'spin'" class="repo-ico repo-spin" @mouseenter="showTip($event, busyTip(row.r))" @mouseleave="tip = null">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-9-9" /><path d="M12 3 8.4.4M12 3l-3.6 2.6" /></svg>
            </span>
            <span v-else-if="busyKind(row.r) === 'pull'" class="repo-ico repo-anim pulling" @mouseenter="showTip($event, busyTip(row.r))" @mouseleave="tip = null">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v14M6 13l6 6 6-6" /></svg>
            </span>
            <span v-else-if="busyKind(row.r) === 'push'" class="repo-ico repo-anim pushing" @mouseenter="showTip($event, busyTip(row.r))" @mouseleave="tip = null">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg>
            </span>
            <svg v-else-if="store.display.icon" class="repo-ico" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="9" r="2"/><path d="M6 7v10M18 11c0 4-5 2-10 6"/></svg>
            <span class="rname" :style="colorStyle(row.colorKey || row.key)">{{ row.name }}</span>
            <span v-if="store.display.branch" class="rbtxt">{{ isActive(row.r) ? store.repo.branch : row.r.branch }}</span>
            <span class="rnum" v-if="hasNum(row.r)">
              <span v-if="store.display.ahead && aheadFor(row.r)" class="cnt up" @mouseenter="showTip($event, '待推送：本地领先远端')" @mouseleave="tip = null">{{ aheadFor(row.r) }}↑</span>
              <span v-if="store.display.behind && behindFor(row.r)" class="cnt down" @mouseenter="showTip($event, '待拉取：远端领先本地（基于上次检查远端）')" @mouseleave="tip = null">{{ behindFor(row.r) }}↓</span>
              <span v-if="store.display.changes && changesFor(row.r)" class="chg-badge" @mouseenter="showTip($event, '待提交：未提交的更改')" @mouseleave="tip = null">{{ changesFor(row.r) }}</span>
            </span>
          </template>
        </div>
      </template>
      <div v-if="!treeRows.length" class="rempty">点 ＋ 添加仓库，或把文件夹拖到这里</div>
    </div>

    <div class="side-title" style="margin-top:8px">{{ store.repo ? store.repo.name : "" }}</div>
    <div class="tree">
      <div class="tgroup" @click="open.branches = !open.branches">{{ open.branches ? "▾" : "▸" }} 分支</div>
      <template v-if="open.branches">
        <div class="titem" v-for="b in localBranches" :key="b.name" :class="{ active: b.current }" @click="switchBranch(b)">
          <span class="glyph">⑂</span>{{ b.name }}
        </div>
      </template>

      <div class="tgroup" @click="open.remotes = !open.remotes">{{ open.remotes ? "▾" : "▸" }} 远端</div>
      <template v-if="open.remotes">
        <div class="titem" v-for="b in remoteBranches" :key="b.name" @click="demo('远端分支 ' + b.name)">
          <span class="glyph">☁</span>{{ b.name }}
        </div>
        <div class="titem" v-if="!remoteBranches.length" style="color:var(--text-3)">（无远端）</div>
      </template>

      <div class="tgroup" @click="open.tags = !open.tags">{{ open.tags ? "▾" : "▸" }} 标签</div>
      <template v-if="open.tags">
        <div class="titem" v-for="t in store.tags" :key="t" @click="demo('标签 ' + t)"><span class="glyph">🏷</span>{{ t }}</div>
        <div class="titem" v-if="!store.tags.length" style="color:var(--text-3)">（无标签）</div>
      </template>

      <div class="tgroup" @click="open.stashes = !open.stashes">{{ open.stashes ? "▾" : "▸" }} 贮藏</div>
      <template v-if="open.stashes">
        <div class="titem" v-for="(s, i) in store.stashes" :key="i" @click="demo('贮藏 ' + s)"><span class="glyph">🗃</span>{{ s }}</div>
        <div class="titem" v-if="!store.stashes.length" style="color:var(--text-3)">（无贮藏）</div>
      </template>
    </div>

    <div v-if="tip" class="tip-bubble" :class="{ below: !tip.above }" :style="{ left: tip.x + 'px', top: tip.y + 'px' }">{{ tip.text }}</div>
    <div v-if="menu" class="ctx-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @mousedown.stop @contextmenu.prevent>
      <template v-for="(it, i) in menu.items" :key="i">
        <div v-if="it.sep" class="ctx-sep"></div>
        <template v-else-if="it.colors">
          <div v-if="menu.showColors" class="ctx-colors">
            <div class="lab">字体颜色</div>
            <div class="swatches">
              <span v-for="c in palette" :key="c" class="swatch" :style="{ background: c }" @click="applyColor(c)"></span>
            </div>
            <div class="ctx-item" @click="applyColor(null)">恢复默认颜色</div>
          </div>
        </template>
        <div v-else-if="it.header" class="ctx-head">{{ it.header }}</div>
        <div v-else class="ctx-item" :class="{ danger: it.danger, disabled: it.disabled, sub: !!it.sub, open: it.sub && menu.subOpen === it.sub }"
             @click="runMenu(it)" @mouseenter="menu.subOpen = it.sub || null" @mouseleave="tip = null">{{ it.label }}<span v-if="it.sub" class="sub-caret">▸</span>
          <div v-if="it.sub && menu.subOpen === it.sub" class="ctx-submenu" @click.stop>
            <div v-for="opt in displayOptions" :key="opt.key" class="ctx-check" @click="toggleDisplay(opt.key)">
              <span class="box" :class="{ on: store.display[opt.key] }">✓</span><span class="lbl">{{ opt.label }}</span>
              <span class="ctx-demo">
                <svg v-if="opt.key === 'icon'" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="9" r="2"/><path d="M6 7v10M18 11c0 4-5 2-10 6"/></svg>
                <span v-else-if="opt.key === 'branch'" class="d-branch">main</span>
                <span v-else-if="opt.key === 'changes'" class="chg-badge">3</span>
                <span v-else-if="opt.key === 'ahead'" class="cnt up">2↑</span>
                <span v-else-if="opt.key === 'behind'" class="cnt down">1↓</span>
              </span>
            </div>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<script>
import { store, openRepo, openIn, openInEditor, currentEditor, openRemoteServer, addRepoPaths, addGroup, renameGroup, renameRepo, toggleGroup, setGroupOpen, deleteGroup, moveRepo, moveGroup, forgetRepo, treeTokens, setItemColor, promptRemoteLogin, toggleDisplay, scanFolder, toggleFolder, renameFolder, deleteFolder, moveFolder, pullRepos, isRepoChecking, checkoutBranch } from "../store.js";
import { pickFolder } from "../dialog.js";
import { getCurrentWebview } from "@tauri-apps/api/webview";

const PALETTE = ["#dc2626", "#d97706", "#ca8a04", "#059669", "#0891b2", "#2563eb", "#7c3aed", "#db2777"];

export default {
  name: "AppSidebar",
  inject: ["toast"],
  emits: ["open-clone"],
  data() {
    return {
      store,
      dragOver: false,
      open: { branches: true, remotes: true, tags: false, stashes: true },
      editing: null,
      cursor: "",
      pendingDrag: null,
      dragItem: null,
      dropTarget: null,
      suppressClick: false,
      menu: null,
      tip: null,
      palette: PALETTE,
      displayOptions: [
        { key: "icon", label: "显示图标" },
        { key: "branch", label: "分支名称" },
        { key: "changes", label: "待提交数" },
        { key: "ahead", label: "待推送数" },
        { key: "behind", label: "待拉取数" },
      ],
    };
  },
  async mounted() {
    window.addEventListener("mousedown", this.onGlobalMouseDown);
    window.addEventListener("keydown", this.onGlobalKey);
    window.addEventListener("pointermove", this.onPointerMove);
    window.addEventListener("pointerup", this.onPointerUp);
    window.addEventListener("pointercancel", this.onPointerCancel);
    window.addEventListener("click", this.onCaptureClick, true);
    if (!window.__TAURI_INTERNALS__) return;
    for (const f of store.folders) scanFolder(f.id);
    this.unlistenDrop = await getCurrentWebview().onDragDropEvent((e) => this.onExternalDrag(e.payload));
  },
  watch: {
    "store.repo"(repo) {
      if (!repo) return;
      this.$nextTick(() => {
        const el = this.$el && this.$el.querySelector(".repo.active");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
  },
  beforeUnmount() {
    window.removeEventListener("mousedown", this.onGlobalMouseDown);
    window.removeEventListener("keydown", this.onGlobalKey);
    window.removeEventListener("pointermove", this.onPointerMove);
    window.removeEventListener("pointerup", this.onPointerUp);
    window.removeEventListener("pointercancel", this.onPointerCancel);
    window.removeEventListener("click", this.onCaptureClick, true);
    if (this.unlistenDrop) this.unlistenDrop();
  },
  computed: {
    localBranches() { return this.store.branches.filter((b) => b.kind === "local"); },
    remoteBranches() { return this.store.branches.filter((b) => b.kind === "remote"); },
    finderLabel() { return /Windows/i.test(navigator.userAgent) ? "在资源管理器中打开" : "在访达中打开"; },
    treeRows() {
      const rows = [];
      const walk = (pid, depth) => {
        for (const t of treeTokens(pid)) {
          if (t.startsWith("f:")) {
            const f = this.store.folders.find((x) => x.id === t.slice(2));
            if (!f) continue;
            const scan = this.store.folderScans[f.id];
            const kids = scan || [];
            rows.push({ kind: "folder", key: t, id: f.id, f, name: f.name, open: f.open, depth, count: scan ? kids.length : null });
            if (!f.open) continue;
            if (scan && !kids.length) rows.push({ kind: "fempty", key: t + ":empty", depth: depth + 1 });
            for (const c of kids) {
              rows.push({
                kind: "repo",
                key: "cr:" + f.id + ":" + c.path,
                colorKey: "r:" + c.path,
                r: { path: c.path, name: c.rel, branch: c.branch },
                name: this.store.aliases[c.path] || c.rel,
                depth: depth + 1,
                child: true,
              });
            }
          } else if (t.startsWith("g:")) {
            const g = this.store.groups.find((x) => x.id === t.slice(2));
            if (!g) continue;
            rows.push({ kind: "group", key: t, id: g.id, g, name: g.name, open: g.open, depth, count: this.countRepos(g.id) });
            if (g.open) walk(g.id, depth + 1);
          } else {
            const r = this.store.repos.find((x) => x.path === t.slice(2));
            if (!r) continue;
            rows.push({ kind: "repo", key: t, r, name: this.store.aliases[r.path] || r.name, depth });
          }
        }
      };
      walk(null, 0);
      return rows;
    },
  },
  methods: {
    isActive(r) { return this.store.repo && r.path === this.store.repo.path; },
    busyKind(r) {
      if (isRepoChecking(r.path)) return "spin";
      if (!this.isActive(r) || !this.store.netOp) return null;
      return this.store.netOp === "pull" || this.store.netOp === "push" ? this.store.netOp : "spin";
    },
    busyTip(r) {
      const op = this.isActive(r) && this.store.netOp;
      const map = { fetch: "正在检查远端（Fetch）…", pull: "正在拉取（Pull）…", push: "正在推送（Push）…" };
      return (op && map[op]) || "正在检查远端（Fetch）…";
    },
    countRepos(gid) {
      let n = 0;
      for (const p of Object.keys(this.store.membership)) if (this.store.membership[p] === gid) n++;
      for (const g of this.store.groups) if (g.parentId === gid) n += this.countRepos(g.id);
      for (const f of this.store.folders) {
        if ((f.parentId || null) !== gid) continue;
        const scan = this.store.folderScans[f.id];
        n += scan ? scan.length : 0;
      }
      return n;
    },
    onRowClick(fn, arg) {
      if (this.suppressClick) return;
      this.cursor = "";
      fn(arg);
    },
    switchRepo(r) { if (!this.isActive(r)) openRepo(r.path); },
    async addRepo(group) {
      const dir = await pickFolder(group ? `选择要添加到「${group.name}」的仓库文件夹` : "选择 Git 仓库或项目文件夹");
      if (dir) await addRepoPaths([dir], group ? group.id : null);
    },
    async addFolder() {
      const dir = await pickFolder("选择项目目录（会自动查找其中的 Git 仓库）");
      if (dir) await addRepoPaths([dir]);
    },
    onExternalDrag(p) {
      if (p.type === "leave") { this.dragOver = false; return; }
      const el = this.$refs.root;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const x = p.position.x / dpr;
      const y = p.position.y / dpr;
      const inside = x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
      if (p.type === "drop") {
        this.dragOver = false;
        if (inside && p.paths && p.paths.length) addRepoPaths(p.paths);
      } else {
        this.dragOver = inside;
      }
    },

    /* 重命名 / 新建分组 */
    isEditing(kind, id) { return !!this.editing && this.editing.kind === kind && this.editing.id === id; },
    beginEdit(kind, id, value) {
      this.editing = { kind, id, value };
      this.$nextTick(() => {
        const el = this.$refs.root && this.$refs.root.querySelector(".inline-rename");
        if (el) { el.focus(); el.select(); }
      });
    },
    commitEdit() {
      const e = this.editing;
      if (!e) return;
      this.editing = null;
      const v = e.value.trim();
      if (e.kind === "g") { if (v) renameGroup(e.id, v); }
      else if (e.kind === "f") { if (v) renameFolder(e.id, v); }
      else renameRepo(e.id, v);
    },
    cancelEdit() { this.editing = null; },
    newGroup(parentGroup) {
      const parentId = parentGroup ? parentGroup.id : null;
      const g = addGroup("新分组", parentId);
      this.beginEdit("g", g.id, g.name);
    },
    toggle(id) { toggleGroup(id); },
    toggleFolder,
    startRenameGroup(g) { this.beginEdit("g", g.id, g.name); },
    startRenameRepo(r) { this.beginEdit("r", r.path, this.store.aliases[r.path] || r.name); },
    folderChildren(row) { return this.store.folderScans[row.id] || []; },
    sumFor(row, fn) {
      let n = 0;
      for (const c of this.folderChildren(row)) n += fn.call(this, { path: c.path });
      return n;
    },
    folderAhead(row) { return this.sumFor(row, this.aheadFor); },
    folderBehind(row) { return this.sumFor(row, this.behindFor); },
    folderChanges(row) { return this.sumFor(row, this.changesFor); },
    folderHasNum(row) {
      return (this.store.display.ahead && this.folderAhead(row)) ||
        (this.store.display.behind && this.folderBehind(row)) ||
        (this.store.display.changes && this.folderChanges(row));
    },
    rescanFolder(f) {
      scanFolder(f.id).then((list) => this.toast(`已重新扫描「${f.name}」：${list.length} 个仓库`));
    },
    async pullFolder(f) {
      let kids = this.store.folderScans[f.id] || [];
      if (!kids.length) kids = await scanFolder(f.id);
      if (!kids.length) { this.toast(`「${f.name}」下没有找到 Git 仓库`); return; }
      this.store.busy = true;
      try {
        const res = await pullRepos(kids.map((c) => c.path));
        const ok = res.filter((r) => r.ok).length;
        const failed = res.filter((r) => !r.ok);
        if (!failed.length) {
          this.toast(`「${f.name}」全部拉取完成：${ok} 个仓库`);
        } else {
          const relOf = (p) => (kids.find((c) => c.path === p) || {}).rel || p;
          const detail = failed.map((r) => `${relOf(r.path)}：${r.error}`).join("；");
          this.toast(`「${f.name}」${ok} 个成功，${failed.length} 个失败（${detail}）`);
        }
      } catch (e) { this.toast(String(e)); }
      finally { this.store.busy = false; }
    },
    removeFolder(f) {
      if (!window.confirm(`移除目录项目「${f.name}」？\n其中的仓库会一并从列表移出（仅移出列表，不会删除磁盘上的文件）。`)) return;
      const norm = (p) => p.replace(/\\/g, "/").toLowerCase();
      const base = norm(f.path).replace(/\/+$/, "");
      const activeInside = this.store.repo && norm(this.store.repo.path).startsWith(base + "/");
      deleteFolder(f.id);
      if (activeInside) this.toast("当前打开的仓库已随目录移出列表");
    },

    toggleDisplay,
    openAddMenu(e) {
      if (this.menu && this.menu.kind === "add") { this.menu = null; return; }
      const r = e.currentTarget.getBoundingClientRect();
      const w = 176;
      this.menu = {
        kind: "add",
        x: Math.max(6, Math.min(r.left, window.innerWidth - w - 8)),
        y: r.bottom + 4,
        target: null,
        showColors: false,
        subOpen: null,
        items: [
          { header: "操作" },
          { label: "从 URL 克隆…", act: () => this.$emit("open-clone") },
          { label: "添加仓库", act: () => this.addRepo() },
          { label: "添加目录项目…", act: () => this.addFolder() },
          { label: "新建分组", act: () => this.newGroup() },
          { sep: true },
          { label: "显示", sub: "display" },
        ],
      };
    },
    /* 树内拖拽：用指针事件，避开 Tauri 原生拖放拦截 */
    rowClasses(row) {
      const dt = this.dropTarget && this.dropTarget.key === row.key ? this.dropTarget : null;
      const di = this.dragItem;
      const isDragged = !!di && (
        row.kind === "folder" ? di.kind === "folder" && di.id === row.id :
        row.kind === "group" ? di.kind === "group" && di.id === row.id :
        row.kind === "repo" && !row.child ? di.kind === "repo" && di.path === row.r.path :
        false
      );
      return {
        active: row.kind === "repo" && this.isActive(row.r),
        cursor: row.key === this.cursor,
        dragging: isDragged,
        "drop-inside": !!dt && dt.pos === "inside",
        "drop-before": !!dt && dt.pos === "before",
        "drop-after": !!dt && dt.pos === "after",
      };
    },
    colorStyle(key) {
      const c = this.store.colors[key];
      return c ? { color: c } : null;
    },    hasNum(r) {
      return (this.store.display.changes && this.changesFor(r)) ||
        (this.store.display.ahead && this.aheadFor(r)) ||
        (this.store.display.behind && this.behindFor(r));
    },
    changesFor(r) {
      const b = this.store.badges[r.path];
      if (b) return b.changes || 0;
      return this.isActive(r) ? (this.store.repo.changes || 0) : 0;
    },
    aheadFor(r) {
      const b = this.store.badges[r.path];
      if (b) return b.ahead || 0;
      return this.isActive(r) ? (this.store.repo.ahead || 0) : 0;
    },
    behindFor(r) {
      const b = this.store.badges[r.path];
      if (b) return b.behind || 0;
      return this.isActive(r) ? (this.store.repo.behind || 0) : 0;
    },
    showTip(e, text) {
      const rect = e.currentTarget.getBoundingClientRect();
      const w = text.length * 11.5 + 18;
      const x = Math.max(6, Math.min(rect.left, window.innerWidth - w - 8));
      const above = rect.top > 42;
      this.tip = { text, x, y: above ? rect.top - 6 : rect.bottom + 6, above };
    },
    focusSelf(e) {
      const t = e.target;
      if (t && t.closest && t.closest("input, textarea, select, button, [contenteditable]")) return;
      this.$el.focus({ preventScroll: true });
    },
    navEntries() {
      return this.treeRows
        .filter((row) => row.kind !== "fempty")
        .map((row) => ({ row, key: row.key, kind: row.kind, depth: row.depth }));
    },
    currentEntry() {
      const ents = this.navEntries();
      const byCursor = ents.find((en) => en.key === this.cursor);
      if (byCursor) return byCursor;
      return ents.find((en) => en.kind === "repo" && this.isActive(en.row.r)) || null;
    },
    applyCursor(entry) {
      this.cursor = entry.key;
      this.$nextTick(() => {
        const el = this.$el.querySelector(".repo.cursor, .rgroup.cursor");
        if (el) el.scrollIntoView({ block: "nearest" });
      });
    },
    moveSel(delta) {
      const ents = this.navEntries();
      if (!ents.length) return;
      const curIdx = ents.findIndex((en) => en.key === this.cursor);
      let idx = curIdx >= 0 ? curIdx : ents.findIndex((en) => en.kind === "repo" && this.isActive(en.row.r));
      if (idx < 0) idx = delta > 0 ? -1 : ents.length;
      const next = Math.max(0, Math.min(ents.length - 1, idx + delta));
      if (next === curIdx) return;
      this.applyCursor(ents[next]);
    },
    setRowOpen(entry, open) {
      const row = entry.row;
      if (row.open === open) return;
      if (entry.kind === "group") setGroupOpen(row.id, open);
      else if (entry.kind === "folder") toggleFolder(row.id);
    },
    cursorToParent(entries, cur) {
      const i = entries.findIndex((en) => en.key === cur.key);
      for (let j = i - 1; j >= 0; j--) {
        if (entries[j].depth < cur.depth) { this.applyCursor(entries[j]); return; }
      }
    },
    moveHorizontal(dir) {
      const entries = this.navEntries();
      const cur = this.currentEntry();
      if (!cur) return;
      const i = entries.findIndex((en) => en.key === cur.key);
      if (dir > 0) {
        if (cur.kind === "repo") return;
        if (!cur.row.open) {
          this.setRowOpen(cur, true);
          return;
        }
        const next = entries[i + 1];
        if (next && next.depth > cur.depth) this.applyCursor(next);
        return;
      }
      if (cur.kind !== "repo" && cur.row.open) {
        this.setRowOpen(cur, false);
        return;
      }
      this.cursorToParent(entries, cur);
    },
    activateCursor() {
      const en = this.currentEntry();
      if (!en) return;
      if (en.kind === "repo") this.switchRepo(en.row.r);
      else if (en.kind === "group") this.toggle(en.row.id);
      else if (en.kind === "folder") toggleFolder(en.row.id);
    },
    onRowPointerDown(e, item) {
      if (!item || e.button !== 0) return;
      if (e.target && e.target.closest && e.target.closest("input")) return;
      this.pendingDrag = { item, x: e.clientX, y: e.clientY };
    },
    onPointerMove(e) {
      if (this.dragItem) {
        e.preventDefault();
        this.updatePointerDrop(e.clientX, e.clientY);
        return;
      }
      const p = this.pendingDrag;
      if (!p) return;
      if (Math.hypot(e.clientX - p.x, e.clientY - p.y) < 5) return;
      this.pendingDrag = null;
      this.editing = null;
      this.menu = null;
      this.tip = null;
      const sel = window.getSelection && window.getSelection();
      if (sel) sel.removeAllRanges();
      this.dragItem = p.item;
      this.updatePointerDrop(e.clientX, e.clientY);
    },
    updatePointerDrop(x, y) {
      this.dropTarget = this.hitDropTarget(x, y);
    },
    hitDropTarget(x, y) {
      const tree = this.$refs.tree;
      if (!tree) return null;
      const tr = tree.getBoundingClientRect();
      if (x < tr.left || x > tr.right || y < tr.top || y > tr.bottom) return null;
      const els = Array.from(tree.querySelectorAll("[data-row-key]"));
      for (const el of els) {
        const r = el.getBoundingClientRect();
        if (y < r.top || y > r.bottom) continue;
        const key = el.getAttribute("data-row-key");
        const row = this.treeRows.find((rw) => rw.key === key);
        if (!row || row.child) return null;
        const pos = this.dropPosForRow(row, y - r.top, r.height);
        return this.validDrop(row, pos) ? { key, pos } : null;
      }
      const lastBottom = els.length ? els[els.length - 1].getBoundingClientRect().bottom : tr.top;
      if (y >= lastBottom) return { key: "__root_end__", pos: "end" };
      return null;
    },
    dropPosForRow(row, y, height) {
      if (row.kind === "group") {
        if (y < height * 0.28) return "before";
        if (y > height * 0.72) return "after";
        return "inside";
      }
      return y < height / 2 ? "before" : "after";
    },
    groupInside(groupId, ancestorId) {
      let cur = groupId;
      const seen = new Set();
      while (cur && !seen.has(cur)) {
        if (cur === ancestorId) return true;
        seen.add(cur);
        const g = this.store.groups.find((x) => x.id === cur);
        cur = g ? g.parentId : null;
      }
      return false;
    },
    dropParentOf(row) {
      if (row.kind === "group") return row.g.parentId || null;
      if (row.kind === "repo") return this.store.membership[row.r.path] || null;
      if (row.kind === "folder") return row.f.parentId || null;
      return null;
    },
    validDrop(row, pos) {
      const item = this.dragItem;
      if (!item) return false;
      if (row.kind === "folder" && pos === "inside") return false;
      if (item.kind === "folder") return true;
      if (item.kind === "group") {
        if (row.kind === "group" && pos === "inside") {
          if (row.id === item.id || this.groupInside(row.id, item.id)) return false;
        } else {
          const parent = this.dropParentOf(row);
          if (parent && this.groupInside(parent, item.id)) return false;
        }
      }
      return true;
    },
    onPointerUp() {
      this.pendingDrag = null;
      const item = this.dragItem;
      const dt = this.dropTarget;
      this.dragItem = null;
      this.dropTarget = null;
      if (!item) return;
      this.suppressClick = true;
      setTimeout(() => { this.suppressClick = false; }, 0);
      if (!dt) return;
      if (dt.pos === "end") {
        if (item.kind === "repo") moveRepo(item.path, null, null);
        else if (item.kind === "folder") moveFolder(item.id, null, null);
        else moveGroup(item.id, null, null);
        return;
      }
      const row = this.treeRows.find((rw) => rw.key === dt.key);
      if (row) this.applyDrop(item, row, dt.pos);
    },
    onPointerCancel() {
      this.pendingDrag = null;
      this.dragItem = null;
      this.dropTarget = null;
    },
    onCaptureClick(e) {
      if (!this.suppressClick) return;
      this.suppressClick = false;
      e.stopPropagation();
      e.preventDefault();
    },
    applyDrop(item, row, pos) {
      if (pos === "inside") {
        setGroupOpen(row.id, true);
        if (item.kind === "repo") moveRepo(item.path, row.id, null);
        else if (item.kind === "folder") moveFolder(item.id, row.id, null);
        else moveGroup(item.id, row.id, null);
        return;
      }
      const parent = this.dropParentOf(row);
      const list = treeTokens(parent);
      const idx = list.indexOf(row.key);
      const before = pos === "before" ? row.key : (idx >= 0 ? list[idx + 1] || null : null);
      if (item.kind === "repo") moveRepo(item.path, parent, before);
      else if (item.kind === "folder") moveFolder(item.id, parent, before);
      else moveGroup(item.id, parent, before);
    },

    /* 右键菜单 */
    onGlobalMouseDown(e) {
      if (!this.menu) return;
      const t = e.target;
      if (t && t.closest && (t.closest(".ctx-menu") || t.closest(".add-drop"))) return;
      this.menu = null;
    },
    onGlobalKey(e) {
      if (e.key === "Escape") {
        this.menu = null;
        if (this.editing) this.cancelEdit();
        return;
      }
      if (document.activeElement !== this.$el || this.menu || this.editing) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        this.moveSel(e.key === "ArrowDown" ? 1 : -1);
      } else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        this.moveHorizontal(e.key === "ArrowRight" ? 1 : -1);
      } else if (e.key === " ") {
        e.preventDefault();
        this.activateCursor();
      }
    },
    openMenu(e, target) {
      this.editing = null;
      const items = [];
      const colorsItem = { colors: true };
      const editorLabel = `在 ${currentEditor().label} 中打开`;
      if (target.kind === "repo") {
        if (!target.child) {
          items.push({ label: "新建分组", act: () => { const g = addGroup("新分组", this.store.membership[target.r.path] || null); this.beginEdit("g", g.id, g.name); } });
          items.push({ label: "添加仓库", act: () => this.addRepo() });
          items.push({ sep: true });
        }
        items.push({ label: this.finderLabel, act: () => openIn("folder", target.r.path) });
        items.push({ label: editorLabel, act: () => openInEditor(target.r.path) });
        items.push({ label: "在终端中打开", act: () => openIn("terminal", target.r.path) });
        const badge = this.store.badges[target.r.path];
        const hasRemote = badge ? badge.has_remote : (this.isActive(target.r) && this.store.repo ? this.store.repo.has_remote : true);
        items.push({ label: "远端登录…", disabled: !hasRemote, act: () => { if (this.isActive(target.r)) promptRemoteLogin(); else openRepo(target.r.path).then(() => promptRemoteLogin()); } });
        items.push({ label: "显示远程服务器", disabled: !hasRemote, act: () => openRemoteServer(target.r.path) });
        items.push({ sep: true });
        items.push({ label: "重命名", act: () => this.startRenameRepo(target.r) });
        items.push({ label: "设置字体颜色", keep: true, act: () => { this.menu.showColors = true; } });
        items.push(colorsItem);
        if (!target.child) {
          items.push({ sep: true });
          items.push({ label: "删除", danger: true, act: () => this.removeRepo(target.r) });
        }
      } else if (target.kind === "folder") {
        items.push({ label: "全部拉取", act: () => this.pullFolder(target.f) });
        items.push({ label: "重新扫描目录", act: () => this.rescanFolder(target.f) });
        items.push({ sep: true });
        items.push({ label: this.finderLabel, act: () => openIn("folder", target.f.path) });
        items.push({ label: editorLabel, act: () => openInEditor(target.f.path) });
        items.push({ label: "在终端中打开", act: () => openIn("terminal", target.f.path) });
        items.push({ sep: true });
        items.push({ label: "重命名", act: () => this.beginEdit("f", target.f.id, target.f.name) });
        items.push({ label: "设置字体颜色", keep: true, act: () => { this.menu.showColors = true; } });
        items.push(colorsItem);
        items.push({ sep: true });
        items.push({ label: "移除目录项目", danger: true, act: () => this.removeFolder(target.f) });
      } else if (target.kind === "group") {
        items.push({ label: "新建子分组", act: () => this.newGroup(target.g) });
        items.push({ label: "添加仓库到此分组", act: () => this.addRepo(target.g) });
        items.push({ sep: true });
        items.push({ label: "重命名", act: () => this.startRenameGroup(target.g) });
        items.push({ label: "设置字体颜色", keep: true, act: () => { this.menu.showColors = true; } });
        items.push(colorsItem);
        items.push({ sep: true });
        items.push({ label: "删除分组", danger: true, act: () => this.removeGroup(target.g) });
      } else {
        items.push({ label: "新建分组", act: () => this.newGroup() });
        items.push({ label: "添加仓库", act: () => this.addRepo() });
        items.push({ label: "添加目录项目…", act: () => this.addFolder() });
      }
      const w = 200, h = items.length * 30 + 20;
      const x = Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8));
      const y = Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8));
      this.menu = { x, y, items, target, showColors: false };
    },
    runMenu(it) {
      if (!it || it.sep || it.header || it.sub || it.disabled) return;
      if (it.act) it.act();
      if (!it.keep) this.menu = null;
    },
    applyColor(color) {
      const t = this.menu && this.menu.target;
      if (t) {
        const key = t.kind === "repo" ? "r:" + t.r.path : t.kind === "group" ? "g:" + t.g.id : t.kind === "folder" ? "f:" + t.f.id : null;
        if (key) setItemColor(key, color);
      }
      this.menu = null;
    },
    removeRepo(r) {
      const name = this.store.aliases[r.path] || r.name;
      if (!window.confirm(`从列表移除「${name}」？\n仅移出列表，不会删除磁盘上的仓库文件。`)) return;
      if (this.isActive(r) && this.store.repo.path === r.path) {
        this.toast("当前打开的仓库已移出列表");
      }
      forgetRepo(r.path);
    },
    removeGroup(g) {
      const empty = this.countRepos(g.id) === 0
        && !this.store.groups.some((x) => x.parentId === g.id)
        && !this.store.folders.some((x) => (x.parentId || null) === g.id);
      if (!empty && !window.confirm(`删除分组「${g.name}」？\n其中的仓库和子分组会移到上级，不会删除磁盘文件。`)) return;
      deleteGroup(g.id);
    },
    async switchBranch(b) {
      if (b.current) return;
      try {
        await checkoutBranch(b.name);
        this.toast(`已切换到分支「${b.name}」`);
      } catch (e) {
        this.toast(typeof e === "string" ? e : (e && e.message) || String(e));
      }
    },
    demo(action) { this.toast(action); },
  },
};
</script>
