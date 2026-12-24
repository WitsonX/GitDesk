<template>
  <div class="changes">
    <div class="filelists">
      <div class="fgroup">
        未暂存 <span class="n">{{ unstaged.length + untracked.length }}</span>
        <span class="act" @click="stageAll" v-if="unstaged.length + untracked.length">全部暂存</span>
      </div>
      <div class="frow" v-for="f in unstaged" :key="'u' + f.path" :class="{ selected: f.path === store.selectedPath && !store.selectedStaged }" @click="select(f, false)">
        <input type="checkbox" :checked="false" @click.stop="stageOne(f)" />
        <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
        <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
      </div>
      <div class="frow" v-for="f in untracked" :key="'n' + f.path" :class="{ selected: f.path === store.selectedPath }" @click="select(f, false)">
        <input type="checkbox" :checked="false" @click.stop="stageOne(f)" />
        <span class="st u">?</span>
        <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
      </div>
      <div class="empty" v-if="!unstaged.length && !untracked.length" style="padding:8px">工作区干净</div>

      <div class="fgroup">
        已暂存 <span class="n">{{ staged.length }}</span>
        <span class="act" @click="unstageAll" v-if="staged.length">全部取消</span>
      </div>
      <div class="frow" v-for="f in staged" :key="'s' + f.path" :class="{ selected: f.path === store.selectedPath && store.selectedStaged }" @click="select(f, true)">
        <input type="checkbox" :checked="true" @click.stop="unstageOne(f)" />
        <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
        <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
      </div>
    </div>
    <div class="commitbox">
      <textarea v-model="message" placeholder="提交信息（必填）…"></textarea>
      <div class="commitrow">
        <label><input type="checkbox" v-model="amend" /> 修补上次提交</label>
        <button class="btn primary" :disabled="store.busy" @click="commit">提交到 {{ store.repo ? store.repo.branch : "" }}</button>
      </div>
    </div>
  </div>
</template>

<script>
import { store, stagedFiles, unstagedFiles, untrackedFiles, stage, unstage, selectFile, doCommit } from "../store.js";
import { statusLabel, statusClass, splitPath } from "../gitutil.js";

export default {
  name: "ChangesPanel",
  inject: ["toast"],
  data() {
    return { store, message: "", amend: false };
  },
  computed: {
    staged() { return stagedFiles(); },
    unstaged() { return unstagedFiles(); },
    untracked() { return untrackedFiles(); },
  },
  watch: {
    "store.commitTrigger"() { this.commit(); },
  },
  methods: {
    statusLabel, statusClass, splitPath,
    select(f, staged) { selectFile(f.path, staged); },
    async stageOne(f) { await stage([f.path]); },
    async unstageOne(f) { await unstage([f.path]); },
    async stageAll() { await stage([...this.unstaged, ...this.untracked].map((f) => f.path)); },
    async unstageAll() { await unstage(this.staged.map((f) => f.path)); },
    async commit() {
      if (!this.message.trim()) { this.toast("请先填写提交信息"); return; }
      if (!this.staged.length) { this.toast("暂存区为空，请先暂存文件"); return; }
      this.store.busy = true;
      try {
        const hash = await doCommit(this.message.trim(), this.amend);
        this.toast("已提交 " + hash);
        this.message = "";
        this.amend = false;
      } catch (e) { this.toast(String(e)); } finally { this.store.busy = false; }
    },
  },
};
</script>