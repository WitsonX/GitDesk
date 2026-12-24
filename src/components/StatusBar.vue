<template>
  <div class="statusbar" v-if="store.repo">
    <span class="sbranch">⑂ {{ store.repo.branch }}</span>
    <span>领先 <b>{{ store.repo.ahead }}</b> · 落后 <b>{{ store.repo.behind }}</b></span>
    <span class="sync" v-if="!store.repo.changes">✓ 工作区干净</span>
    <span v-else style="color:var(--amber)">{{ store.repo.changes }} 个变更</span>
    <div class="right">
      <span>{{ store.repo.path }}</span>
    </div>
  </div>
</template>

<script>
import { store } from "../store.js";

export default {
  name: "StatusBar",
  data() {
    return { store };
  },
};
</script>