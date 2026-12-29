<template>
  <div class="overlay" @mousedown.self="close">
    <div class="modal exclude-modal" role="dialog" aria-label="排除的文件 / 目录">
      <div class="ex-head">
        <span class="ex-title">排除的文件 / 目录</span>
        <button type="button" class="ex-clear" :disabled="!text.trim()" @click="clearAll">清空</button>
      </div>

      <div class="ex-body">
        <textarea ref="input" class="ex-textarea" :value="text" placeholder="每行一条规则，例如：&#10;package.json&#10;*.local&#10;dist/" spellcheck="false" autocorrect="off" autocapitalize="off" autocomplete="off"
                  @input="onInput"></textarea>
        <p class="ex-hint">每行一条规则，例如 package.json、*.local、dist/。普通文字按“路径包含”匹配；含 * 或 ? 时按通配规则（* 可跨目录，末尾 / 表示整个目录；不含 / 的通配规则对任意层级文件名生效）。不分大小写，只影响未暂存区列表的显示，不影响「全部暂存」和规则按钮，也不影响 Git 拉取与更新。已暂存列表始终完整显示。所有仓库共用这一份排除清单。</p>

        <div v-if="hiddenFiles.length" class="ex-hidden">
          <div class="ex-hidden-head" @click="showHidden = !showHidden">
            <svg class="ex-chev" :class="{ open: showHidden }" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
            <span>已隐藏的文件（{{ hiddenFiles.length }}）</span>
            <span class="ex-hidden-sub">点击文件查看差异</span>
          </div>
          <div v-if="showHidden" class="ex-hidden-list">
            <div v-for="f in hiddenFiles" :key="f.path" class="ex-hrow" @click="openHidden(f)">
              <span class="st" :class="statusClass(f)">{{ statusLabel(f) }}</span>
              <span class="ex-hpath">{{ f.path }}</span>
            </div>
          </div>
        </div>
      </div>

      <div class="ex-foot">
        <span class="ex-meta">{{ ruleCount }} 条规则，当前仓库隐藏 {{ hiddenCount }} 个未暂存文件</span>
        <button type="button" class="btn primary ex-done" @click="close">完成</button>
      </div>
    </div>
  </div>
</template>

<script>
import { store, setExcludeRulesText, unstagedFiles, untrackedFiles, selectFile } from "../store.js";
import { parseExcludeRules, createExcludeMatcher } from "../excludeRules.js";
import { statusLabel, statusClass } from "../gitutil.js";

export default {
  name: "ExcludeFilesDialog",
  emits: ["close"],
  data() {
    return { store, showHidden: true };
  },
  computed: {
    text() { return store.excludeRulesText; },
    ruleCount() { return parseExcludeRules(this.text).length; },
    hiddenFiles() {
      if (!this.ruleCount) return [];
      const match = createExcludeMatcher(this.text);
      const map = new Map();
      for (const f of [...unstagedFiles(), ...untrackedFiles()]) {
        if (!map.has(f.path) && match(f.path)) map.set(f.path, f);
      }
      return [...map.values()].sort((a, b) => a.path.localeCompare(b.path));
    },
    hiddenCount() { return this.hiddenFiles.length; },
  },
  mounted() {
    window.addEventListener("keydown", this.onKey, true);
    this.$nextTick(() => { if (this.$refs.input) this.$refs.input.focus(); });
  },
  beforeUnmount() {
    window.removeEventListener("keydown", this.onKey, true);
  },
  methods: {
    statusLabel,
    statusClass,
    openHidden(f) {
      selectFile(f.path, false);
      this.close();
    },
    onInput(e) { setExcludeRulesText(e.target.value); },
    clearAll() {
      setExcludeRulesText("");
      if (this.$refs.input) this.$refs.input.focus();
    },
    close() { this.$emit("close"); },
    onKey(e) {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      this.close();
    },
  },
};
</script>

<style scoped>
.exclude-modal { width: 580px; border-radius: 14px; padding: 20px 22px 16px; }
.ex-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
.ex-title { font-size: 14.5px; font-weight: 600; color: var(--text); }
.ex-clear { border: none; background: none; padding: 2px 4px; font-size: 12.5px; color: var(--accent); cursor: pointer; border-radius: 4px; }
.ex-clear:hover:not(:disabled) { background: var(--accent-soft); }
.ex-clear:disabled { color: var(--text-3); cursor: default; }
.ex-body { display: flex; flex-direction: column; }
.ex-textarea {
  width: 100%; height: 190px; resize: vertical; min-height: 110px; max-height: 46vh;
  border: 1.5px solid var(--text-2); border-radius: 10px; padding: 12px 14px;
  font: 13px/1.65 var(--mono); color: var(--text); background: var(--panel); outline: none;
  transition: border-color .15s, box-shadow .15s;
}
.ex-textarea:focus { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
.ex-textarea::placeholder { color: var(--text-3); font-family: inherit; font-size: 12px; }
.ex-hint { margin-top: 12px; font-size: 12px; line-height: 1.65; color: var(--text-2); }
.ex-hidden { margin-top: 12px; border: 1px solid var(--border); border-radius: 8px; background: #fafbfc; overflow: hidden; }
.ex-hidden-head { display: flex; align-items: center; gap: 6px; padding: 6px 10px; font-size: 12px; font-weight: 600; color: var(--text); cursor: pointer; user-select: none; }
.ex-hidden-head:hover { background: var(--bg); }
.ex-chev { transition: transform .12s; color: var(--text-3); }
.ex-chev.open { transform: rotate(90deg); }
.ex-hidden-sub { margin-left: auto; font-size: 11px; font-weight: 400; color: var(--text-3); }
.ex-hidden-list { max-height: min(190px, 24vh); overflow-y: auto; padding: 4px; border-top: 1px solid var(--border); background: var(--panel); }
.ex-hrow { display: flex; align-items: center; gap: 8px; padding: 4px 6px; border-radius: 5px; cursor: pointer; }
.ex-hrow:hover { background: var(--bg); }
.ex-hpath { font: 11.5px/1.4 var(--mono); color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ex-foot { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-top: 16px; }
.ex-meta { font-size: 12px; color: var(--text-2); }
.ex-done { padding-left: 24px; padding-right: 24px; white-space: nowrap; }
</style>
