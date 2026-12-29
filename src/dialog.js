import { open, ask } from "@tauri-apps/plugin-dialog";

export async function pickFolder(title) {
  const sel = await open({ directory: true, multiple: false, title: title || "选择文件夹" });
  return typeof sel === "string" ? sel : null;
}

// 原生异步确认框：window.confirm 在 macOS WebView 里会提前返回，导致未点确定就执行操作
export async function confirmDialog(message, opts = {}) {
  try {
    return await ask(message, {
      title: opts.title || "GitDesk",
      kind: opts.kind || "info",
      okLabel: opts.okLabel || "确定",
      cancelLabel: opts.cancelLabel || "取消",
    });
  } catch {
    return window.confirm(message);
  }
}