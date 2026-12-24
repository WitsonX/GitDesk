import { open } from "@tauri-apps/plugin-dialog";

export async function pickFolder(title) {
  const sel = await open({ directory: true, multiple: false, title: title || "选择文件夹" });
  return typeof sel === "string" ? sel : null;
}