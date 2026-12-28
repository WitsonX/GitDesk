<template>
  <div class="overlay" @mousedown.self="$emit('close')">
    <div class="modal login-modal">
      <div class="modal-head">
        <span class="t">远端登录</span>
        <button class="x" title="关闭" @click="$emit('close')">✕</button>
      </div>
      <form @submit.prevent="submit">
        <div class="modal-body">
          <div class="init-note">
            <template v-if="supported">远端 <code>{{ info.host }}</code> 需要登录。输入用户名和密码（或访问令牌），会保存到系统钥匙串，不写入本项目。</template>
            <template v-else>当前远端不是 HTTP(S) 地址（{{ info.url || "未配置 origin" }}），无需在此输入密码；SSH 远端请配置本机 SSH 密钥。</template>
          </div>
          <div class="field">
            <label>远端地址</label>
            <input class="input mono" :value="info.url" readonly />
          </div>
          <template v-if="supported">
            <div class="field">
              <label>用户名 <span class="req">*</span></label>
              <input ref="user" class="input" v-model="username" placeholder="远端账号" autocomplete="username" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </div>
            <div class="field" style="margin-bottom:0">
              <label>密码 / 令牌 <span class="req">*</span></label>
              <input class="input" type="password" v-model="password" placeholder="密码或访问令牌" autocomplete="current-password" autocorrect="off" autocapitalize="off" spellcheck="false" />
            </div>
          </template>
        </div>
        <div class="modal-foot">
          <span class="meta">{{ supported ? "凭据存入系统钥匙串" : "仅支持 HTTP(S) 远端" }}</span>
          <span class="grow"></span>
          <button type="button" class="btn" @click="$emit('close')">{{ supported ? "取消" : "关闭" }}</button>
          <button v-if="supported" type="submit" class="btn primary" :disabled="busy">{{ busy ? "登录中…" : "登录并重试" }}</button>
        </div>
      </form>
    </div>
  </div>
</template>

<script>
import { submitAuth } from "../store.js";

export default {
  name: "RemoteLoginDialog",
  inject: ["toast"],
  emits: ["close"],
  props: { info: { type: Object, required: true } },
  data() {
    return { username: this.info.username || "", password: "", busy: false };
  },
  computed: {
    supported() {
      return this.info.protocol === "http" || this.info.protocol === "https";
    },
  },
  mounted() {
    this.$nextTick(() => {
      const el = this.$refs.user;
      if (el) {
        el.focus();
        if (el.value) el.select();
      }
    });
  },
  methods: {
    async submit() {
      if (!this.username.trim()) { this.toast("请填写用户名"); return; }
      if (!this.password) { this.toast("请填写密码或令牌"); return; }
      this.busy = true;
      try {
        await submitAuth(this.username.trim(), this.password);
        this.toast("登录成功");
        this.$emit("close");
      } catch (e) { this.toast(String(e)); } finally { this.busy = false; }
    },
  },
};
</script>
