import { createApp } from "vue";
import App from "./App.vue";
import "./styles/base.css";
import "./styles/app.css";
import "./styles/real.css";

window.addEventListener("error", (e) => console.error("[GitDesk] error:", e.message, e.error && e.error.stack));
window.addEventListener("unhandledrejection", (e) => console.error("[GitDesk] unhandledrejection:", e.reason));

createApp(App).mount("#app");

// 关闭 macOS WebKit 的自动更正 / 自动大写（输入框下方弹出的「D49a ✕」建议气泡）
// 模板里已显式标注，这里再兜住后续新增的输入框
document.addEventListener("focusin", (e) => {
  const el = e.target;
  if (!(el instanceof HTMLElement)) return;
  if (!el.matches('input:not([type="checkbox"]):not([type="radio"]):not([type="number"]):not([type="range"]), textarea')) return;
  if (!el.hasAttribute("autocorrect")) el.setAttribute("autocorrect", "off");
  if (!el.hasAttribute("autocapitalize")) el.setAttribute("autocapitalize", "off");
  if (!el.hasAttribute("spellcheck")) el.setAttribute("spellcheck", "false");
}, true);
