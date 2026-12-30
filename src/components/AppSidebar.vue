<template>
  <div class="sidebar" :class="{ 'drop-target': dragOver, 'tree-dragging': !!dragItem }" ref="root" tabindex="-1" @pointerdown="focusSelf">
    <div class="side-title">仓库
      <span class="title-actions">
        <span v-if="hasTreeContainers" class="add all-toggle" role="button" :aria-label="toggleContainersTip"
              @click.stop="toggleContainers" @mouseenter="showTip($event, toggleContainersTip)" @mouseleave="tip = null">
          <svg v-if="allContainersClosed" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M8 9.5l4-4 4 4" />
            <path d="M8 14.5l4 4 4-4" />
          </svg>
          <svg v-else width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M8 5.5l4 4 4-4" />
            <path d="M8 18.5l4-4 4 4" />
          </svg>
        </span>
        <span class="add add-drop" title="操作" @click="openAddMenu($event)">
          <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/></svg>
        </span>
      </span>
    </div>
    <div class="repo-tree" :class="{ 'drop-root': dropTarget && dropTarget.pos === 'end' }" ref="tree"
         @contextmenu.self.prevent="openMenu($event, { kind: 'blank' })" @scroll="menu = null; tip = null">
      <template v-for="row in treeRows" :key="row.key">
        <div v-if="row.kind === 'folder'" class="rgroup rfolder" :class="[rowClasses(row), { 'folded-item': row.folded }]" :style="{ paddingLeft: (row.depth * 16 + 16) + 'px' }"
             :data-row-key="row.key"
             @pointerdown="onRowPointerDown($event, { kind: 'folder', id: row.id })" @click="onRowClick(toggleFolder, row.id)"
             @contextmenu.prevent.stop="openMenu($event, { kind: 'folder', f: row.f })">
          <span class="tw" :style="{ left: (row.depth * 16) + 'px' }">
            <svg class="chev" :class="{ open: row.open }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 6l6 6-6 6" />
            </svg>
          </span>
          <svg v-if="store.display.icon" class="folder-ico" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
          <input v-if="isEditing('f', row.id)" class="inline-rename" v-model="editing.value" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @click.stop @dblclick.stop @mousedown.stop @pointerdown.stop
                 @keydown.enter.stop="commitEdit" @keydown.esc.stop="cancelEdit" @blur="commitEdit" />
          <span v-else class="gname" :style="colorStyle(row.key)">{{ row.name }}</span>
          <span class="fside">
            <button v-if="store.display.folderEditor" type="button" class="ed-open" aria-label="在编辑器中打开目录" @pointerdown.stop @mousedown.stop @click.stop="openInEditor(row.f.path)" @mouseenter="showTip($event, editorTipText())" @mouseleave="tip = null">
              <svg width="15" height="15" viewBox="122 128 780 780" fill="currentColor" aria-hidden="true"><path d="M815.5 845.836h-607c-39.701 0-72-32.299-72-72v-512c0-39.701 32.299-72 72-72h607c39.701 0 72 32.299 72 72v512c0 39.701-32.299 72-72 72z m-607-608c-13.234 0-24 10.766-24 24v512c0 13.233 10.766 24 24 24h607c13.233 0 24-10.767 24-24v-512c0-13.234-10.767-24-24-24h-607z" /><path d="M333.785 529.334l58.638 78.185c7.62 10.16 5.561 24.574-4.599 32.194-10.16 7.62-24.574 5.561-32.194-4.599l-68.986-91.982a22.973 22.973 0 0 1 0-27.595l68.986-91.982c7.62-10.16 22.034-12.219 32.194-4.599s12.219 22.034 4.599 32.194l-58.638 78.184z m297.791 78.184c-7.62 10.16-5.561 24.574 4.599 32.194 10.16 7.62 24.574 5.561 32.194-4.599l68.986-91.982a22.973 22.973 0 0 0 0-27.595l-68.986-91.982c-7.62-10.16-22.034-12.219-32.194-4.599s-12.219 22.034-4.599 32.194l58.638 78.185-58.638 78.184z m-120.128 18.788c-2.529 12.446-14.668 20.485-27.114 17.956-12.446-2.529-20.485-14.668-17.956-27.114 0.056-0.275 0.117-0.549 0.183-0.822l45.991-206.959c2.529-12.446 14.668-20.485 27.114-17.956 12.446 2.529 20.485 14.668 17.956 27.114-0.056 0.275-0.117 0.549-0.183 0.822l-45.991 206.959z" /></svg>
            </button>
            <span class="gcount">{{ row.count == null ? 0 : row.count }}</span>
          </span>
        </div>
        <div v-else-if="row.kind === 'fempty'" class="fempty" :style="{ paddingLeft: (row.depth * 16 + (store.display.icon ? 35 : 16)) + 'px' }">未找到 Git 仓库</div>
        <div v-else-if="row.kind === 'group'" class="rgroup" :class="[rowClasses(row), { 'folded-item': row.folded }]" :style="{ paddingLeft: (row.depth * 16 + 16) + 'px' }"
             :data-row-key="row.key"
             @pointerdown="onRowPointerDown($event, { kind: 'group', id: row.id })" @click="onRowClick(toggle, row.id)"
             @contextmenu.prevent.stop="openMenu($event, { kind: 'group', g: row.g })">
          <span class="tw" :style="{ left: (row.depth * 16) + 'px' }">
            <svg class="chev" :class="{ open: row.open }" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 6l6 6-6 6" />
            </svg>
          </span>
          <svg v-if="store.display.icon" class="grp-ico" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l9 5-9 5-9-5 9-5z" /><path d="M3 13l9 5 9-5" /></svg>
          <input v-if="isEditing('g', row.id)" class="inline-rename" v-model="editing.value" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @click.stop @dblclick.stop @mousedown.stop @pointerdown.stop
                 @keydown.enter.stop="commitEdit" @keydown.esc.stop="cancelEdit" @blur="commitEdit" />
          <span v-else class="gname" :style="colorStyle(row.key)">{{ row.name }}</span>
          <span class="gcount">{{ row.count }}</span>
        </div>
        <div v-else-if="row.kind === 'foldbox'" class="foldbar" :class="[rowClasses(row), { expanded: row.open }]" :data-row-key="row.key"
             @click="onFoldBarClick"
             @contextmenu.prevent.stop="tip = null; openMenu($event, { kind: 'foldbox' })"
             @mouseenter="showTip($event, foldBarTip, true)" @mouseleave="tip = null">
          <span v-if="row.open" class="fl-line"></span>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 3.5v5.5M9.5 6.5 12 9l2.5-2.5" />
            <path d="M0 12h24" stroke-dasharray="3 2.4" />
            <path d="M12 20.5V15M9.5 17.5 12 15l2.5 2.5" />
          </svg>
          <span v-if="row.open" class="fl-line"></span>
        </div>
        <div v-else class="repo" :class="[rowClasses(row), { 'two-line': store.display.branch && showRepoMeta(row), 'has-icon': store.display.icon || !!busyKind(row.r), 'folded-item': row.folded }]" :style="{ paddingLeft: (row.depth * 16 + 16) + 'px' }"
             :data-row-key="row.key"
             @pointerdown="onRowPointerDown($event, row.child ? null : { kind: 'repo', path: row.r.path })" @click="onRowClick(switchRepo, row.r)"
             @contextmenu.prevent.stop="openMenu($event, { kind: 'repo', r: row.r, child: row.child })">
          <input v-if="isEditing('r', row.r.path)" class="inline-rename" v-model="editing.value" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" @click.stop @dblclick.stop @mousedown.stop @pointerdown.stop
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
            <span v-if="store.display.branch && showRepoMeta(row)" class="rbtxt">{{ branchLabel(row.r) }}</span>
            <span class="rnum" v-if="showRepoMeta(row) && (hasNum(row.r) || store.display.repoEditor)">
              <button type="button" v-if="store.display.repoEditor" class="ed-open" aria-label="在编辑器中打开仓库" @pointerdown.stop @mousedown.stop @click.stop="openInEditor(row.r.path)" @mouseenter="showTip($event, editorTipText())" @mouseleave="tip = null">
                <svg width="15" height="15" viewBox="122 128 780 780" fill="currentColor" aria-hidden="true"><path d="M815.5 845.836h-607c-39.701 0-72-32.299-72-72v-512c0-39.701 32.299-72 72-72h607c39.701 0 72 32.299 72 72v512c0 39.701-32.299 72-72 72z m-607-608c-13.234 0-24 10.766-24 24v512c0 13.233 10.766 24 24 24h607c13.233 0 24-10.767 24-24v-512c0-13.234-10.767-24-24-24h-607z" /><path d="M333.785 529.334l58.638 78.185c7.62 10.16 5.561 24.574-4.599 32.194-10.16 7.62-24.574 5.561-32.194-4.599l-68.986-91.982a22.973 22.973 0 0 1 0-27.595l68.986-91.982c7.62-10.16 22.034-12.219 32.194-4.599s12.219 22.034 4.599 32.194l-58.638 78.184z m297.791 78.184c-7.62 10.16-5.561 24.574 4.599 32.194 10.16 7.62 24.574 5.561 32.194-4.599l68.986-91.982a22.973 22.973 0 0 0 0-27.595l-68.986-91.982c-7.62-10.16-22.034-12.219-32.194-4.599s-12.219 22.034-4.599 32.194l58.638 78.185-58.638 78.184z m-120.128 18.788c-2.529 12.446-14.668 20.485-27.114 17.956-12.446-2.529-20.485-14.668-17.956-27.114 0.056-0.275 0.117-0.549 0.183-0.822l45.991-206.959c2.529-12.446 14.668-20.485 27.114-17.956 12.446 2.529 20.485 14.668 17.956 27.114-0.056 0.275-0.117 0.549-0.183 0.822l-45.991 206.959z" /></svg>
              </button>
              <span v-if="store.display.ahead && aheadFor(row.r)" class="cnt up" @mouseenter="showTip($event, '待推送：本地领先远端')" @mouseleave="tip = null">{{ aheadFor(row.r) }}↑</span>
              <span v-if="store.display.behind && behindFor(row.r)" class="cnt down" @mouseenter="showTip($event, '待拉取：远端领先本地（基于上次检查远端）')" @mouseleave="tip = null">{{ behindFor(row.r) }}↓</span>
              <span v-if="store.display.changes && changesFor(row.r)" class="chg-badge" @mouseenter="showTip($event, changesTip(row.r))" @mouseleave="tip = null">{{ changesFor(row.r) }}</span>
            </span>
          </template>
        </div>
      </template>
      <div v-if="!treeRows.length" class="rempty">点 ＋ 添加仓库，或把文件夹拖到这里</div>
    </div>

    <div class="side-title side-tree-title">{{ store.repo ? store.repo.name : "" }}</div>
    <div class="tree" @scroll="menu = null; tip = null">
      <div class="tgroup" @click="open.branches = !open.branches">{{ open.branches ? "▾" : "▸" }} 分支</div>
      <template v-if="open.branches">
        <div class="titem" v-for="b in localBranches" :key="b.name" :class="{ active: b.current }"
             @click="selectBranch(b)" @dblclick="switchBranch(b)" @contextmenu.prevent.stop="openBranchMenu($event, b)"
             :title="b.current ? '当前分支 · 单击在历史列表选中此分支的提交' : '单击：在历史列表选中此分支的提交\n双击：切换到此分支\n右键：删除分支'">
          <span class="glyph">⑂</span>{{ b.name }}
        </div>
      </template>

      <div class="tgroup" @click="open.remotes = !open.remotes">{{ open.remotes ? "▾" : "▸" }} 远端</div>
      <template v-if="open.remotes">
        <template v-for="row in remoteRows" :key="row.key">
          <div v-if="row.kind === 'node'" class="titem tnode ttree" :style="{ paddingLeft: remotePad(row) + 'px' }"
               @click="toggleRemoteNode(row.path)" :title="row.path">
            <span class="tcaret">{{ row.open ? "▾" : "▸" }}</span>
            <span class="glyph">
              <svg v-if="row.depth === 0" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M17.5 19a4.5 4.5 0 0 0 .5-8.97A6 6 0 0 0 6.3 8.4 4.5 4.5 0 0 0 6.5 19h11z" /></svg>
              <svg v-else width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
            </span>
            <span class="tlabel">{{ row.name }}</span>
            <span class="tnum">{{ row.count }}</span>
          </div>
          <div v-else class="titem ttree" :style="{ paddingLeft: remotePad(row) + 'px' }"
               @click="selectRemoteBranch(row.branch)" @contextmenu.prevent.stop="openBranchMenu($event, { name: row.branch, kind: 'remote', current: false })"
               :title="row.branch + '\n单击：在历史列表选中此远端分支的提交\n右键：删除分支'">
            <span class="glyph">⑂</span>
            <span class="tlabel">{{ row.name }}</span>
          </div>
        </template>
        <div class="titem" v-if="!remoteBranches.length" style="color:var(--text-3)">（无远端）</div>
      </template>

      <div class="tgroup" @click="toggleTags">{{ open.tags ? "▾" : "▸" }} 标签</div>
      <template v-if="open.tags">
        <div class="titem" v-for="t in store.tags" :key="t" @click="demo('标签 ' + t)"><span class="glyph">🏷</span>{{ t }}</div>
        <div class="titem" v-if="!store.tags.length" style="color:var(--text-3)">（无标签）</div>
      </template>

      <div class="tgroup" @click="toggleStashes">{{ open.stashes ? "▾" : "▸" }} 贮藏</div>
      <template v-if="open.stashes">
        <div class="titem stash-row" v-for="s in store.stashes" :key="s.reflog"
             :class="{ sel: store.selectedStash === s.reflog }" :title="stashTip(s)"
             @click="stashSelect(s)" @dblclick="applyStash(s)" @contextmenu.prevent.stop="openStashMenu($event, s)">
          <span class="glyph">🗃</span><span class="st-ref">{{ s.reflog }}</span><span class="tlabel">{{ stashLabel(s.message) }}</span>
        </div>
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
                <svg v-else-if="opt.key === 'repoEditor' || opt.key === 'folderEditor'" width="15" height="15" viewBox="122 128 780 780" fill="currentColor" aria-hidden="true"><path d="M815.5 845.836h-607c-39.701 0-72-32.299-72-72v-512c0-39.701 32.299-72 72-72h607c39.701 0 72 32.299 72 72v512c0 39.701-32.299 72-72 72z m-607-608c-13.234 0-24 10.766-24 24v512c0 13.233 10.766 24 24 24h607c13.233 0 24-10.767 24-24v-512c0-13.234-10.767-24-24-24h-607z" /><path d="M333.785 529.334l58.638 78.185c7.62 10.16 5.561 24.574-4.599 32.194-10.16 7.62-24.574 5.561-32.194-4.599l-68.986-91.982a22.973 22.973 0 0 1 0-27.595l68.986-91.982c7.62-10.16 22.034-12.219 32.194-4.599s12.219 22.034 4.599 32.194l-58.638 78.184z m297.791 78.184c-7.62 10.16-5.561 24.574 4.599 32.194 10.16 7.62 24.574 5.561 32.194-4.599l68.986-91.982a22.973 22.973 0 0 0 0-27.595l-68.986-91.982c-7.62-10.16-22.034-12.219-32.194-4.599s-12.219 22.034-4.599 32.194l58.638 78.185-58.638 78.184z m-120.128 18.788c-2.529 12.446-14.668 20.485-27.114 17.956-12.446-2.529-20.485-14.668-17.956-27.114 0.056-0.275 0.117-0.549 0.183-0.822l45.991-206.959c2.529-12.446 14.668-20.485 27.114-17.956 12.446 2.529 20.485 14.668 17.956 27.114-0.056 0.275-0.117 0.549-0.183 0.822l-45.991 206.959z" /></svg>
              </span>
            </div>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<script>
import { store, openRepo, openIn, openInEditor, currentEditor, openRemoteServer, addRepoPaths, addGroup, renameGroup, renameRepo, toggleGroup, setGroupOpen, deleteGroup, moveRepo, moveGroup, forgetRepo, treeTokens, setItemColor, promptRemoteLogin, toggleDisplay, scanFolder, toggleFolder, setFolderOpen, renameFolder, deleteFolder, moveFolder, pullRepos, isRepoChecking, isRepoPulling, isRepoFolded, isTokenFolded, foldToken, unfoldToken, toggleFoldBox, setFoldBoxOpen, checkoutBranch, selectCommit, revealCommit, selectStash as selectStashEntry, stashAction, loadTags, loadStashes, sameRepoPath, badgePendingCounts } from "../store.js";
import { pickFolder, confirmDialog } from "../dialog.js";
import { relativeDate } from "../gitutil.js";
import { getCurrentWebview } from "@tauri-apps/api/webview";

const PALETTE = ["#dc2626", "#d97706", "#ca8a04", "#059669", "#0891b2", "#2563eb", "#7c3aed", "#db2777"];

// 远端树里已展开的节点路径（远端名或 origin/feature 这类分支前缀），默认全部折叠
function loadExpandedRemotes() {
  try {
    const arr = JSON.parse(localStorage.getItem("gitdesk.expandedRemotes") || "[]");
    return Array.isArray(arr) ? arr.filter((x) => typeof x === "string") : [];
  } catch { return []; }
}

export default {
  name: "AppSidebar",
  inject: ["toast"],
  emits: ["open-clone"],
  data() {
    return {
      store,
      dragOver: false,
      open: { branches: true, remotes: true, tags: false, stashes: true },
      expandedRemotes: loadExpandedRemotes(),
      editing: null,
      cursor: "",
      pendingDrag: null,
      dragItem: null,
      dropTarget: null,
      suppressClick: false,
      menu: null,
      tip: null,
      batchPulling: false,
      branchClickTimer: null,
      palette: PALETTE,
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
  beforeUnmount() {
    window.removeEventListener("mousedown", this.onGlobalMouseDown);
    window.removeEventListener("keydown", this.onGlobalKey);
    window.removeEventListener("pointermove", this.onPointerMove);
    window.removeEventListener("pointerup", this.onPointerUp);
    window.removeEventListener("pointercancel", this.onPointerCancel);
    window.removeEventListener("click", this.onCaptureClick, true);
    clearTimeout(this.branchClickTimer);
    if (this.unlistenDrop) this.unlistenDrop();
  },
  computed: {
    displayOptions() {
      return [
        { key: "icon", label: "显示图标" },
        { key: "branch", label: "分支名称" },
        { key: "changes", label: "待提交数" },
        { key: "ahead", label: "待推送数" },
        { key: "behind", label: "待拉取数" },
        { key: "repoEditor", label: "仓库打开图标" },
        { key: "folderEditor", label: "目录打开图标" },
      ];
    },
    localBranches() { return this.store.branches.filter((b) => b.kind === "local"); },
    remoteBranches() { return this.store.branches.filter((b) => b.kind === "remote"); },
    // 远端分支按「远端 → 分支路径（/ 分段）」组成树，再摊平成可折叠行
    remoteRows() {
      const roots = new Map();
      for (const b of this.remoteBranches) {
        const cut = b.name.indexOf("/");
        // 合法远端分支名一定含 /；不含 / 的多为 origin/HEAD 这类符号引用，不计数也不生成叶子
        if (cut === -1) continue;
        const remote = b.name.slice(0, cut);
        const rest = cut === -1 ? "" : b.name.slice(cut + 1);
        let top = roots.get(remote);
        if (!top) { top = { name: remote, children: new Map(), branch: "", count: 0 }; roots.set(remote, top); }
        top.count++;
        let node = top;
        for (const seg of rest.split("/").filter(Boolean)) {
          let next = node.children.get(seg);
          if (!next) { next = { name: seg, children: new Map(), branch: "", count: 0 }; node.children.set(seg, next); }
          next.count++;
          node = next;
        }
        if (node !== top) node.branch = b.name;
      }
      const byName = (a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });
      const rows = [];
      const walk = (nodes, depth, parentPath) => {
        for (const n of [...nodes.values()].sort(byName)) {
          const path = parentPath ? parentPath + "/" + n.name : n.name;
          if (n.children.size) {
            const open = this.expandedRemotes.includes(path);
            rows.push({ kind: "node", key: "n:" + path, name: n.name, path, count: n.count, depth, open });
            if (open) walk(n.children, depth + 1, path);
          } else {
            rows.push({ kind: "branch", key: "b:" + n.branch, name: n.name, branch: n.branch, depth });
          }
        }
      };
      walk(roots, 0, "");
      return rows;
    },
    finderLabel() { return /Windows/i.test(navigator.userAgent) ? "在资源管理器中打开" : "在访达中打开"; },
    treeRows() {
      const rows = [];
      const foldedSet = new Set(this.store.folded);
      const walkTokens = (pid, depth, inFoldBox) => {
        for (const t of treeTokens(pid)) {
          if (foldedSet.has(t)) continue;
          pushToken(t, depth, inFoldBox);
        }
      };
      const pushToken = (t, depth, inFoldBox) => {
        const prefix = inFoldBox ? "fb:" + t : t;
        if (t.startsWith("f:")) {
          const f = this.store.folders.find((x) => x.id === t.slice(2));
          if (!f) return;
          const scan = this.store.folderScans[f.id];
          const kids = (scan || []).filter((c) => !foldedSet.has("r:" + c.path));
          rows.push({ kind: "folder", key: prefix, id: f.id, f, name: f.name, open: f.open, depth, count: scan ? kids.length : null, folded: inFoldBox, inFoldBox });
          if (!f.open) return;
          if (scan && !kids.length) rows.push({ kind: "fempty", key: prefix + ":empty", depth: depth + 1, inFoldBox });
          for (const c of kids) {
            rows.push({
              kind: "repo",
              key: "cr:" + f.id + ":" + c.path + (inFoldBox ? ":fb" : ""),
              colorKey: "r:" + c.path,
              r: { path: c.path, name: c.rel, branch: c.branch },
              name: this.store.aliases[c.path] || c.rel,
              depth: depth + 1,
              child: true,
              inFoldBox,
            });
          }
        } else if (t.startsWith("g:")) {
          const g = this.store.groups.find((x) => x.id === t.slice(2));
          if (!g) return;
          rows.push({ kind: "group", key: prefix, id: g.id, g, name: g.name, open: g.open, depth, count: this.countRepos(g.id), folded: inFoldBox, inFoldBox });
          if (g.open) walkTokens(g.id, depth + 1, inFoldBox);
        } else {
          const p = t.slice(2);
          const r = this.store.repos.find((x) => x.path === p) || this.repoInfoFor(p);
          if (!r) return;
          rows.push({ kind: "repo", key: prefix, colorKey: "r:" + p, r: { path: p, name: r.base || r.name, branch: r.branch }, name: this.store.aliases[p] || r.name, depth, folded: inFoldBox, inFoldBox });
        }
      };
      walkTokens(null, 0, false);
      // 折叠区为空时不显示折叠条；拖拽过程中仍保留以便拖入首个折叠项
      if (this.store.folded.length || this.dragItem) {
        rows.push({ kind: "foldbox", key: "foldbox", open: this.store.foldOpen, depth: 0 });
        if (this.store.foldOpen) {
          for (const t of this.store.folded) pushToken(t, 0, true);
        }
      }
      return rows;
    },
    foldBarTip() {
      const n = this.store.folded.length;
      if (!n) return "折叠区（0 项）：拖仓库、分组或目录到这里收起，不参与全部拉取";
      return this.store.foldOpen ? `收起折叠区（已折叠 ${n} 项）` : `展开折叠区（已折叠 ${n} 项）`;
    },
    hasTreeContainers() {
      return this.store.groups.length > 0 || this.store.folders.length > 0;
    },
    allContainersClosed() {
      return this.hasTreeContainers && this.store.groups.every((g) => !g.open) && this.store.folders.every((f) => !f.open);
    },
    toggleContainersTip() {
      return this.allContainersClosed ? "展开所有分组和目录" : "收起所有分组和目录";
    },
  },
  methods: {
    toggleContainers() {
      this.setAllContainers(this.allContainersClosed);
      if (this.tip) this.tip.text = this.toggleContainersTip;
    },
    setAllContainers(open) {
      for (const g of this.store.groups) setGroupOpen(g.id, open);
      for (const f of this.store.folders) setFolderOpen(f.id, open);
      this.tip = null;
    },
    toggleTags() {
      this.open.tags = !this.open.tags;
      if (this.open.tags) loadTags();
    },
    toggleStashes() {
      this.open.stashes = !this.open.stashes;
      if (this.open.stashes) loadStashes();
    },
    isActive(r) {
      // 切换中优先高亮目标仓库（pendingRepo），切换完成回落到 store.repo。
      const p = this.store.pendingRepo || (this.store.repo && this.store.repo.path);
      return sameRepoPath(p, r.path);
    },
    branchLabel(r) {
      // 切换中（pendingRepo 尚未落地）store.repo 仍是旧仓库，其 branch 会张冠李戴；
      // 此时直接用侧边栏自己读到的 r.branch 才是目标仓库的真实分支名。
      if (this.store.pendingRepo && sameRepoPath(this.store.pendingRepo, r.path)) return r.branch;
      return this.isActive(r) ? this.store.repo.branch : r.branch;
    },
    repoInfoFor(p) {
      const r = this.store.repos.find((x) => x.path === p);
      if (r) return { path: p, name: this.store.aliases[p] || r.name, base: r.name, branch: r.branch || "" };
      for (const id of Object.keys(this.store.folderScans)) {
        const c = (this.store.folderScans[id] || []).find((x) => x.path === p);
        if (c) return { path: p, name: this.store.aliases[p] || c.rel, base: c.rel, branch: c.branch || "" };
      }
      if (!p) return null;
      const base = p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;
      return { path: p, name: this.store.aliases[p] || base, base, branch: "" };
    },
    toggleFoldBox,
    setFoldBoxOpen,
    onFoldBarClick() {
      this.tip = null;
      toggleFoldBox();
    },
    busyKind(r) {
      if (isRepoPulling(r.path)) return "pull";
      if (isRepoChecking(r.path)) return "spin";
      if (!this.isActive(r) || !this.store.netOp) return null;
      return this.store.netOp === "pull" || this.store.netOp === "push" ? this.store.netOp : "spin";
    },
    busyTip(r) {
      if (isRepoPulling(r.path)) return "正在拉取（Pull）…";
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
    showRepoMeta(row) { return !row.inFoldBox || this.isActive(row.r); },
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
    rescanFolder(f) {
      scanFolder(f.id).then((list) => this.toast(`已重新扫描「${f.name}」：${list.length} 个仓库`));
    },
    async folderKidsFor(f) {
      let kids = this.store.folderScans[f.id];
      if (!kids || !kids.length) kids = await scanFolder(f.id);
      return kids || [];
    },
    async collectGroupPaths(pid, skipFolded) {
      const out = [];
      for (const t of treeTokens(pid || null)) {
        if (skipFolded && isTokenFolded(t)) continue;
        if (t.startsWith("r:")) out.push(t.slice(2));
        else if (t.startsWith("f:")) {
          const f = this.store.folders.find((x) => x.id === t.slice(2));
          if (!f) continue;
          const kids = await this.folderKidsFor(f);
          for (const c of kids) out.push(c.path);
        } else if (t.startsWith("g:")) {
          out.push(...await this.collectGroupPaths(t.slice(2), skipFolded));
        }
      }
      return out;
    },
    async pullFolder(f) {
      let kids = this.store.folderScans[f.id] || [];
      if (!kids.length) kids = await scanFolder(f.id);
      if (!kids.length) { this.toast(`「${f.name}」下没有找到 Git 仓库`); return; }
      await this.runBatchPull(`「${f.name}」`, kids.map((c) => c.path));
    },
    async pullGroup(g) {
      const all = await this.collectGroupPaths(g.id, false);
      const visible = await this.collectGroupPaths(g.id, true);
      await this.runBatchPull(`「${g.name}」`, all, visible);
    },
    async pullAll() {
      const all = await this.collectGroupPaths(null, false);
      const visible = await this.collectGroupPaths(null, true);
      await this.runBatchPull("", all, visible);
    },
    async runBatchPull(scopeLabel, rawPaths, allowedPaths) {
      if (this.batchPulling) return;
      const all = [...new Set(rawPaths)];
      const paths = [...new Set(allowedPaths || all)].filter((p) => !isRepoFolded(p));
      const keptSet = new Set(paths);
      const foldedSkipped = all.filter((p) => !keptSet.has(p)).length;
      const skipNote = foldedSkipped ? `（折叠区 ${foldedSkipped} 个已跳过）` : "";
      if (!paths.length) {
        this.toast(`${scopeLabel || ""}没有可拉取的仓库${skipNote}`);
        return;
      }
      this.batchPulling = true;
      try {
        const res = await pullRepos(paths);
        const ok = res.filter((r) => r.ok).length;
        const failed = res.filter((r) => !r.ok);
        if (!failed.length) {
          this.toast(`${scopeLabel}全部拉取完成：${ok} 个仓库${skipNote}`);
        } else {
          const detail = failed.slice(0, 3).map((r) => {
            const name = (this.repoInfoFor(r.path) || {}).name || r.path;
            const err = String(r.error || "").split("\n")[0].slice(0, 40);
            return `${name}：${err}`;
          }).join("；");
          this.toast(`${scopeLabel}${ok} 个成功，${failed.length} 个失败${skipNote}（${detail}${failed.length > 3 ? " 等" : ""}）`);
        }
      } catch (e) { this.toast(String(e)); }
      finally { this.batchPulling = false; }
    },
    async removeFolder(f) {
      const ok = await confirmDialog(`移除目录项目「${f.name}」？\n其中的仓库会一并从列表移出（仅移出列表，不会删除磁盘上的文件）。`);
      if (!ok) return;
      const norm = (p) => p.replace(/\\/g, "/").toLowerCase();
      const base = norm(f.path).replace(/\/+$/, "");
      const activeInside = this.store.repo && norm(this.store.repo.path).startsWith(base + "/");
      deleteFolder(f.id);
      if (activeInside) this.toast("当前打开的仓库已随目录移出列表");
    },

    toggleDisplay,
    openInEditor,
    editorTipText() { return `在 ${currentEditor().label} 中打开`; },
    openAddMenu(e) {
      if (this.menu && this.menu.kind === "add") { this.menu = null; return; }
      const r = e.currentTarget.getBoundingClientRect();
      const w = 196;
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
          { label: "全部拉取（不含折叠）", act: () => this.pullAll() },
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
        "drop-inside": !!dt && (dt.pos === "inside" || dt.pos === "foldbox"),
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
      if (b) return badgePendingCounts(b).visible;
      return this.isActive(r) && this.store.repo ? (this.store.repo.changes || 0) : 0;
    },
    changesTip(r) {
      const b = this.store.badges[r.path];
      if (!b) return "待提交：未提交的更改";
      const { visible, hidden } = badgePendingCounts(b);
      return hidden > 0 ? `待提交：${visible} 个（另有 ${hidden} 个已被排除规则隐藏）` : "待提交：未提交的更改";
    },
    aheadFor(r) {
      const b = this.store.badges[r.path];
      if (b) return b.ahead || 0;
      return this.isActive(r) && this.store.repo ? (this.store.repo.ahead || 0) : 0;
    },
    behindFor(r) {
      const b = this.store.badges[r.path];
      if (b) return b.behind || 0;
      return this.isActive(r) && this.store.repo ? (this.store.repo.behind || 0) : 0;
    },
    showTip(e, text, forceBelow = false) {
      const rect = e.currentTarget.getBoundingClientRect();
      const w = text.length * 11.5 + 18;
      const x = Math.max(6, Math.min(rect.left, window.innerWidth - w - 8));
      const above = !forceBelow && rect.top > 42;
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
      else if (entry.kind === "foldbox") setFoldBoxOpen(open);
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
      else if (en.kind === "foldbox") toggleFoldBox();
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
        if (!row) return null;
        if (row.kind === "foldbox" || row.inFoldBox) {
          return this.validDrop(row, "foldbox") ? { key, pos: "foldbox" } : null;
        }
        if (row.child) return null;
        const pos = this.dropPosForRow(row, y - r.top, r.height);
        return this.validDrop(row, pos) ? { key, pos } : null;
      }
      const lastBottom = els.length ? els[els.length - 1].getBoundingClientRect().bottom : tr.top;
      if (y >= lastBottom) return { key: "__root_end__", pos: "end" };
      return null;
    },
    dropPosForRow(row, y, height) {
      if (row.kind === "foldbox") return "inside";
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
    itemToken(item) {
      return item.kind === "repo" ? "r:" + item.path : item.kind === "group" ? "g:" + item.id : item.kind === "folder" ? "f:" + item.id : null;
    },
    validDrop(row, pos) {
      const item = this.dragItem;
      if (!item) return false;
      if (row.kind === "foldbox" || pos === "foldbox" || row.inFoldBox) {
        return !!this.itemToken(item);
      }
      if (row.folded && row.kind === "repo") return false;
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
      const token = this.itemToken(item);
      if (row.kind === "foldbox" || pos === "foldbox") {
        if (token && !isTokenFolded(token)) {
          foldToken(token);
          this.toast("已移入折叠区，全部拉取会跳过它");
        }
        return;
      }
      if (token && isTokenFolded(token)) unfoldToken(token);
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
      } else if (e.key === " " || (e.key === "Enter" && !e.isComposing)) {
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
        const token = "r:" + target.r.path;
        const folded = isTokenFolded(token);
        items.push({ label: folded ? "移出折叠区" : "移入折叠区", act: () => {
          if (folded) { unfoldToken(token); this.toast("已移出折叠区"); }
          else { foldToken(token); this.toast("已移入折叠区，全部拉取会跳过它"); }
        } });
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
        const ft = "f:" + target.f.id;
        const fFolded = isTokenFolded(ft);
        items.push({ label: fFolded ? "移出折叠区" : "移入折叠区", act: () => {
          if (fFolded) { unfoldToken(ft); this.toast("已移出折叠区"); }
          else { foldToken(ft); this.toast("已移入折叠区，全部拉取会跳过它"); }
        } });
        items.push({ label: "重命名", act: () => this.beginEdit("f", target.f.id, target.f.name) });
        items.push({ label: "设置字体颜色", keep: true, act: () => { this.menu.showColors = true; } });
        items.push(colorsItem);
        items.push({ sep: true });
        items.push({ label: "移除目录项目", danger: true, act: () => this.removeFolder(target.f) });
      } else if (target.kind === "group") {
        items.push({ label: "全部拉取", act: () => this.pullGroup(target.g) });
        items.push({ sep: true });
        items.push({ label: "新建子分组", act: () => this.newGroup(target.g) });
        items.push({ label: "添加仓库到此分组", act: () => this.addRepo(target.g) });
        items.push({ sep: true });
        const gt = "g:" + target.g.id;
        const gFolded = isTokenFolded(gt);
        items.push({ label: gFolded ? "移出折叠区" : "移入折叠区", act: () => {
          if (gFolded) { unfoldToken(gt); this.toast("已移出折叠区"); }
          else { foldToken(gt); this.toast("已移入折叠区，全部拉取会跳过该分组"); }
        } });
        items.push({ label: "重命名", act: () => this.startRenameGroup(target.g) });
        items.push({ label: "设置字体颜色", keep: true, act: () => { this.menu.showColors = true; } });
        items.push(colorsItem);
        items.push({ sep: true });
        items.push({ label: "删除分组", danger: true, act: () => this.removeGroup(target.g) });
      } else if (target.kind === "foldbox") {
        items.push({ label: "全部移出折叠区", act: () => {
          for (const t of [...this.store.folded]) unfoldToken(t);
          this.toast("已全部移出折叠区");
        } });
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
    async removeRepo(r) {
      const name = this.store.aliases[r.path] || r.name;
      const ok = await confirmDialog(`从列表移除「${name}」？\n仅移出列表，不会删除磁盘上的仓库文件。`);
      if (!ok) return;
      if (this.isActive(r)) {
        this.toast("当前打开的仓库已移出列表");
      }
      forgetRepo(r.path);
    },
    async removeGroup(g) {
      const empty = this.countRepos(g.id) === 0
        && !this.store.groups.some((x) => x.parentId === g.id)
        && !this.store.folders.some((x) => (x.parentId || null) === g.id);
      if (!empty) {
        const ok = await confirmDialog(`删除分组「${g.name}」？\n其中的仓库和子分组会移到上级，不会删除磁盘文件。`);
        if (!ok) return;
      }
      deleteGroup(g.id);
    },
    // 分支行右键：切换到此分支 / 打开「删除分支」页并预选
    openBranchMenu(e, b) {
      this.tip = null;
      const items = [];
      if (b.kind === "local" && !b.current) {
        items.push({ label: "切换到此分支", act: () => this.switchBranch(b) });
        items.push({ sep: true });
      }
      items.push({ label: "删除分支…", danger: true, disabled: !!b.current, act: () => this.askDeleteBranch(b) });
      const w = 200, h = items.length * 30 + 20;
      const x = Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8));
      const y = Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8));
      this.menu = { x, y, items, target: null, showColors: false };
    },
    askDeleteBranch(b) {
      this.menu = null;
      this.store.branchPrompt = { tab: "delete", preselect: `${b.kind}:${b.name}` };
    },
    // 单击只在历史列表里选中该分支尖端提交（不筛选、不切换）；延迟执行，双击时取消
    selectBranch(b) {
      clearTimeout(this.branchClickTimer);
      this.branchClickTimer = setTimeout(() => {
        this.branchClickTimer = null;
        this.selectBranchTip(b.hash);
      }, 220);
    },
    async selectBranchTip(hash) {
      if (!hash) return;
      try {
        if (store.commits.some((c) => c.hash === hash)) await selectCommit(hash);
        else await revealCommit(hash);
      } catch (e) {
        this.toast(typeof e === "string" ? e : (e && e.message) || String(e));
      }
    },
    async switchBranch(b) {
      clearTimeout(this.branchClickTimer);
      this.branchClickTimer = null;
      if (b.current) return;
      try {
        await checkoutBranch(b.name);
        this.toast(`已切换到分支「${b.name}」`);
      } catch (e) {
        this.toast(typeof e === "string" ? e : (e && e.message) || String(e));
      }
    },
    // 远端树行缩进：每层 12px；叶子不留箭头列，仅退一个箭头位（8+5），避免左侧空太多
    remotePad(row) {
      const base = 10 + row.depth * 12;
      return row.kind === "node" ? base : base + 13;
    },
    // 单击选中（底部显示该贮藏的文件与差异），双击或右键「应用贮藏…」打开应用对话框
    async stashSelect(s) {
      try { await selectStashEntry(s.reflog); }
      catch (e) { this.toast(typeof e === "string" ? e : (e && e.message) || String(e)); }
    },
    stashLabel(message) {
      if (!message) return "（无描述）";
      return message.replace(/^WIP on /, "").replace(/^On /, "").replace(/^[^:]+: /, "");
    },
    stashTip(s) {
      const when = s.time ? relativeDate(s.time) : "";
      return `${s.reflog}${s.hash ? " · " + s.hash : ""}${when ? " · " + when : ""}\n${s.message}\n单击：查看贮藏内容　双击：应用　右键：更多`;
    },
    async applyStash(s) {
      this.menu = null;
      // 先确保底部加载的是这条贮藏的文件，弹窗里的「包含 N 个文件」才准确
      try { await selectStashEntry(s.reflog); }
      catch (e) { this.toast(typeof e === "string" ? e : (e && e.message) || String(e)); }
      this.store.stashApplyPrompt = { ...s };
    },
    // 贮藏条目：右键菜单提供应用 / 应用并删除 / 删除
    openStashMenu(e, s) {
      this.tip = null;
      const items = [
        { label: "应用贮藏…", act: () => this.applyStash(s) },
        { label: "应用并删除记录", act: () => this.stashAct("pop", s) },
        { sep: true },
        { label: "删除贮藏", danger: true, act: () => this.confirmStashDrop(s) },
      ];
      const w = 200, h = items.length * 30 + 20;
      this.menu = {
        x: Math.max(6, Math.min(e.clientX, window.innerWidth - w - 8)),
        y: Math.max(6, Math.min(e.clientY, window.innerHeight - h - 8)),
        items, target: null, showColors: false,
      };
    },
    async stashAct(action, s) {
      if (this.store.busy) return;
      this.store.busy = true;
      try {
        this.toast(await stashAction(action, s.reflog));
      } catch (err) {
        this.toast(typeof err === "string" ? err : (err && err.message) || String(err));
      } finally { this.store.busy = false; }
    },
    async confirmStashDrop(s) {
      const ok = await confirmDialog(`删除贮藏 ${s.reflog}「${s.message}」？此操作不可恢复。`);
      if (!ok) return;
      this.stashAct("drop", s);
    },
    // 远端分支不能双击检出，单击同样只选中其尖端提交
    selectRemoteBranch(name) {
      const b = this.store.branches.find((x) => x.kind === "remote" && x.name === name);
      if (b) this.selectBranchTip(b.hash);
    },
    toggleRemoteNode(path) {
      const set = new Set(this.expandedRemotes);
      if (set.has(path)) set.delete(path); else set.add(path);
      this.expandedRemotes = [...set];
      try { localStorage.setItem("gitdesk.expandedRemotes", JSON.stringify(this.expandedRemotes)); } catch { /* 忽略隐私模式写入失败 */ }
    },
    demo(action) { this.toast(action); },
  },
};
</script>
