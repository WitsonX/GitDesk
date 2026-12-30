<template>
  <div class="overlay" @mousedown.self="$emit('close')">
    <div class="settings">
      <div class="modal-head">
        <span class="t">设置</span>
        <button class="x" title="关闭" @click="$emit('close')">✕</button>
      </div>
      <div class="settings-body">
        <div class="settings-nav">
          <button v-for="g in groups" :key="g.id" :class="{ active: active === g.id }" @click="goto(g.id)">{{ g.label }}</button>
        </div>
        <div class="settings-content">
          <div class="set-group" id="g-general">
            <h3>通用</h3>
            <div class="set-row">
              <input type="checkbox" id="s1" v-model="prefs.restore" />
              <div class="txt"><label for="s1">启动时恢复上次打开的仓库</label><div class="d">关闭后再打开，直接回到上次的仓库与分支</div></div>
            </div>
            <div class="set-row">
              <input type="checkbox" id="s2" v-model="prefs.confirmClose" />
              <div class="txt"><label for="s2">关闭前确认未提交变更</label><div class="d">有未提交文件时弹出确认，避免误关丢失现场</div></div>
            </div>
            <div class="set-row">
              <div class="txt">打开仓库后自动检查远端<div class="d">打开仓库后等待多久自动检查远端（Fetch）；选「不自动检查」后可随时点工具栏「检查远端」</div></div>
              <select class="select" v-model="prefs.autoFetchDelay">
                <option v-for="o in autoFetchOptions" :key="o.value" :value="o.value">{{ o.label }}</option>
              </select>
            </div>
            <div class="set-row">
              <div class="txt">编辑器<div class="d">仓库与目录右键「在 … 中打开」使用的编辑器</div></div>
              <select class="select" v-model="prefs.editor"><option v-for="e in editorOptions" :key="e.id" :value="e.id">{{ e.label }}</option></select>
            </div>
            <div v-if="prefs.editor === 'custom'" class="set-row">
              <div class="txt">自定义编辑器命令<div class="d">应用名（如 Nova）或命令行；{path} 代表路径，省略则自动追加</div></div>
              <input class="input mono" style="width: 260px" v-model="prefs.editorCustom" placeholder="如 Nova 或 code -r {path}" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </div>
          </div>

          <div class="set-group" id="g-appearance">
            <h3>外观</h3>
            <div class="set-row">
              <div class="txt">主题<div class="d">界面整体配色（ forthcoming）</div></div>
              <div class="radio-line">
                <label><input type="radio" value="light" v-model="prefs.theme" /> 浅色</label>
                <label><input type="radio" value="dark" v-model="prefs.theme" /> 深色</label>
                <label><input type="radio" value="system" v-model="prefs.theme" /> 跟随系统</label>
              </div>
            </div>
            <div class="set-row">
              <div class="txt">等宽字体<div class="d">diff、哈希与分支名使用的字体</div></div>
              <select class="select" v-model="prefs.monoFont"><option>SF Mono</option><option>Menlo</option><option>JetBrains Mono</option><option>Consolas</option></select>
            </div>
          </div>

          <div class="set-group" id="g-git">
            <h3>Git</h3>
            <div class="set-row">
              <div class="txt">默认分支名<div class="d">新建仓库时的初始分支</div></div>
              <input class="input mono" v-model="prefs.defaultBranch" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </div>
            <div class="set-row">
              <div class="txt">拉取策略<div class="d">「拉取」按钮的默认行为（ forthcoming）</div></div>
              <div class="radio-line">
                <label><input type="radio" value="merge" v-model="prefs.pullStrategy" /> 合并</label>
                <label><input type="radio" value="rebase" v-model="prefs.pullStrategy" /> 变基</label>
                <label><input type="radio" value="ff" v-model="prefs.pullStrategy" /> 仅快进</label>
              </div>
            </div>
          </div>

          <div class="set-group" id="g-about">
            <h3>关于</h3>
            <div class="set-row"><div class="txt">GitDesk<div class="d">版本 0.1.0 · Tauri 2 + Vue 3 · 后端调用系统 git</div></div></div>
          </div>
        </div>
      </div>
      <div class="modal-foot">
        <span class="meta">更改即时保存</span>
        <span class="grow"></span>
        <button class="btn primary" @click="$emit('close')">完成</button>
      </div>
    </div>
  </div>
</template>

<script>
import { EDITOR_PRESETS, rescheduleAutoFetch } from "../store.js";

const KEY = "gitdesk.prefs";
const DEFAULTS = { restore: true, confirmClose: true, autoFetchDelay: 10, editor: "vscode", editorCustom: "", theme: "light", monoFont: "SF Mono", defaultBranch: "main", pullStrategy: "merge" };

export default {
  name: "SettingsDialog",
  emits: ["close"],
  data() {
    let saved = {};
    try { saved = JSON.parse(localStorage.getItem(KEY)) || {}; } catch { saved = {}; }
    return {
      active: "g-general",
      editorOptions: EDITOR_PRESETS,
      autoFetchOptions: [
        { value: 0, label: "不自动检查" },
        { value: 5, label: "5 秒" },
        { value: 10, label: "10 秒" },
        { value: 30, label: "30 秒" },
        { value: 60, label: "1 分钟" },
        { value: 180, label: "3 分钟" },
        { value: 300, label: "5 分钟" },
      ],
      groups: [
        { id: "g-general", label: "通用" },
        { id: "g-appearance", label: "外观" },
        { id: "g-git", label: "Git" },
        { id: "g-about", label: "关于" },
      ],
      prefs: { ...DEFAULTS, ...saved },
      lastAutoFetchDelay: null,
    };
  },
  created() {
    this.lastAutoFetchDelay = this.prefs.autoFetchDelay;
  },
  watch: {
    prefs: {
      deep: true,
      handler(v) {
        localStorage.setItem(KEY, JSON.stringify(v));
        if (v.autoFetchDelay !== this.lastAutoFetchDelay) {
          this.lastAutoFetchDelay = v.autoFetchDelay;
          rescheduleAutoFetch();
        }
      },
    },
  },
  methods: {
    goto(id) {
      this.active = id;
      const el = document.getElementById(id);
      if (el) el.scrollIntoView({ behavior: "smooth", block: "start" });
    },
  },
};
</script>