<template>
  <div class="changes">
    <div class="commit-info">
      <div class="ci-top">
        <span class="ci-hash">{{ info ? info.short : "" }}</span>
        <span class="ci-subject">{{ info ? info.subject : "" }}</span>
      </div>
      <div class="ci-meta" v-if="info">{{ info.author }} · {{ info.date }}</div>
    </div>
    <div class="filelists">
      <div class="fgroup">本次提交改动 <span class="n">{{ store.commitFiles.length }}</span></div>
      <div class="frow" v-for="f in store.commitFiles" :key="f.path" :class="{ selected: f.path === store.commitPath }" @click="selectCommitFile(f.path)">
        <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
        <span class="fname"><span class="fdir">{{ splitPath(f.path).dir }}</span>{{ splitPath(f.path).name }}</span>
      </div>
      <div class="empty" v-if="!store.commitFiles.length" style="padding:8px">该提交无文件改动</div>
    </div>
  </div>
</template>

<script>
import { store, selectCommitFile, selectedCommitInfo } from "../store.js";
import { statusLabel, statusClass, splitPath } from "../gitutil.js";

export default {
  name: "CommitChanges",
  data() {
    return { store };
  },
  computed: {
    info() { return selectedCommitInfo(); },
  },
  methods: {
    selectCommitFile, statusLabel, statusClass, splitPath,
  },
};
</script>