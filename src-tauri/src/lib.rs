mod git;

use git::AppState;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::Manager;

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn spawn_checked(mut cmd: Command, fail_msg: &str) -> Result<(), String> {
    let out = cmd.output().map_err(|e| format!("{fail_msg}：{e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { fail_msg.to_string() } else { format!("{fail_msg}：{err}") })
    }
}

#[cfg(target_os = "macos")]
fn open_folder(p: &Path) -> Result<(), String> {
    let mut c = Command::new("open");
    c.arg(p);
    spawn_checked(c, "无法在访达中打开")
}

#[cfg(target_os = "windows")]
fn open_folder(p: &Path) -> Result<(), String> {
    Command::new("explorer")
        .arg(p)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法在资源管理器中打开：{e}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_folder(p: &Path) -> Result<(), String> {
    let mut c = Command::new("xdg-open");
    c.arg(p);
    spawn_checked(c, "无法在文件管理器中打开")
}

// (显示名, macOS 应用名, 命令行可执行名)
fn editor_preset(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "vscode-insiders" => ("VS Code Insiders", "Visual Studio Code - Insiders", "code-insiders"),
        "cursor" => ("Cursor", "Cursor", "cursor"),
        "trae" => ("Trae", "Trae", "trae"),
        "windsurf" => ("Windsurf", "Windsurf", "windsurf"),
        "zed" => ("Zed", "Zed", "zed"),
        "sublime" => ("Sublime Text", "Sublime Text", "subl"),
        "webstorm" => ("WebStorm", "WebStorm", "webstorm"),
        _ => ("VS Code", "Visual Studio Code", "code"),
    }
}

#[cfg(unix)]
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(unix)]
fn open_editor_custom(cmd: &str, p: &Path) -> Result<(), String> {
    let q = shell_quote(&p.to_string_lossy());
    let script = if cmd.contains("{path}") { cmd.replace("{path}", &q) } else { format!("{cmd} {q}") };
    let mut c = Command::new("sh");
    c.arg("-c").arg(script);
    spawn_checked(c, "无法打开编辑器")
}

#[cfg(windows)]
fn open_editor_custom(cmd: &str, p: &Path) -> Result<(), String> {
    let q = format!("\"{}\"", p.display());
    let script = if cmd.contains("{path}") { cmd.replace("{path}", &q) } else { format!("{cmd} {q}") };
    let mut c = Command::new("cmd");
    c.args(["/C", &script]);
    spawn_checked(c, "无法打开编辑器")
}

#[cfg(target_os = "macos")]
fn open_editor(p: &Path, id: &str, custom: &str) -> Result<(), String> {
    if id == "custom" {
        let cmd = custom.trim();
        if cmd.is_empty() {
            return Err("未填写自定义编辑器命令，请到「设置 → 通用 → 自定义编辑器命令」中填写".to_string());
        }
        if cmd.contains("{path}") || cmd.chars().any(char::is_whitespace) {
            return open_editor_custom(cmd, p);
        }
        // 单个词先按应用名打开（支持应用名或 .app 路径），失败再当 PATH 中的命令试
        let mut app_cmd = Command::new("open");
        app_cmd.args(["-a", cmd]).arg(p);
        if spawn_checked(app_cmd, "").is_ok() {
            return Ok(());
        }
        let mut bin_cmd = Command::new(cmd);
        bin_cmd.arg(p);
        return spawn_checked(bin_cmd, &format!("无法通过「{cmd}」打开，请检查编辑器名称或命令"));
    }
    let (label, app, _) = editor_preset(id);
    let mut c = Command::new("open");
    c.args(["-a", app]).arg(p);
    spawn_checked(c, &format!("无法打开 {label}，请确认已安装"))
}

#[cfg(windows)]
fn open_editor(p: &Path, id: &str, custom: &str) -> Result<(), String> {
    if id == "custom" {
        let cmd = custom.trim();
        if cmd.is_empty() {
            return Err("未填写自定义编辑器命令，请到「设置 → 通用 → 自定义编辑器命令」中填写".to_string());
        }
        return open_editor_custom(cmd, p);
    }
    let (label, _, bin) = editor_preset(id);
    let mut c = Command::new("cmd");
    c.args(["/C", bin]).arg(p);
    spawn_checked(c, &format!("无法打开 {label}，请确认已安装并加入 PATH"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_editor(p: &Path, id: &str, custom: &str) -> Result<(), String> {
    if id == "custom" {
        let cmd = custom.trim();
        if cmd.is_empty() {
            return Err("未填写自定义编辑器命令，请到「设置 → 通用 → 自定义编辑器命令」中填写".to_string());
        }
        if cmd.contains("{path}") || cmd.chars().any(char::is_whitespace) {
            return open_editor_custom(cmd, p);
        }
        let mut c = Command::new(cmd);
        c.arg(p);
        return spawn_checked(c, &format!("无法打开 {cmd}，请确认已安装"));
    }
    let (label, _, bin) = editor_preset(id);
    let mut c = Command::new(bin);
    c.arg(p);
    spawn_checked(c, &format!("无法打开 {label}，请确认已安装"))
}

#[cfg(target_os = "macos")]
fn open_terminal(p: &Path) -> Result<(), String> {
    let mut c = Command::new("open");
    c.args(["-a", "Terminal"]).arg(p);
    spawn_checked(c, "无法打开终端")
}

#[cfg(target_os = "windows")]
fn open_terminal(p: &Path) -> Result<(), String> {
    if Command::new("wt").arg("-d").arg(p).spawn().is_ok() {
        return Ok(());
    }
    Command::new("cmd")
        .current_dir(p)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法打开终端：{e}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_terminal(p: &Path) -> Result<(), String> {
    for term in ["x-terminal-emulator", "xterm"] {
        if Command::new(term).current_dir(p).spawn().is_ok() {
            return Ok(());
        }
    }
    Err("无法打开终端，请确认已安装终端程序".to_string())
}

#[cfg(target_os = "macos")]
fn open_default(p: &Path) -> Result<(), String> {
    let mut c = Command::new("open");
    c.arg(p);
    spawn_checked(c, "无法打开文件")
}

#[cfg(target_os = "windows")]
fn open_default(p: &Path) -> Result<(), String> {
    let mut c = Command::new("cmd");
    c.args(["/C", "start", ""]).arg(p);
    spawn_checked(c, "无法打开文件")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_default(p: &Path) -> Result<(), String> {
    let mut c = Command::new("xdg-open");
    c.arg(p);
    spawn_checked(c, "无法打开文件")
}

#[cfg(target_os = "macos")]
fn reveal_path(p: &Path) -> Result<(), String> {
    let mut c = Command::new("open");
    c.arg("-R").arg(p);
    spawn_checked(c, "无法在访达中显示")
}

#[cfg(target_os = "windows")]
fn reveal_path(p: &Path) -> Result<(), String> {
    let mut c = Command::new("explorer");
    c.arg(format!("/select,{}", p.display()));
    c.spawn().map(|_| ()).map_err(|e| format!("无法在资源管理器中显示：{e}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn reveal_path(p: &Path) -> Result<(), String> {
    match p.parent() {
        Some(dir) => open_folder(dir),
        None => open_folder(p),
    }
}

#[cfg(target_os = "macos")]
fn quick_look(p: &Path) -> Result<(), String> {
    Command::new("qlmanage")
        .arg("-p")
        .arg(p)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法打开快速查看：{e}"))
}

#[cfg(not(target_os = "macos"))]
fn quick_look(_p: &Path) -> Result<(), String> {
    Err("当前系统不支持快速查看".to_string())
}

#[tauri::command]
fn open_in(kind: String, path: String, editor_id: Option<String>, editor_cmd: Option<String>) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("路径不存在：{path}"));
    }
    match kind.as_str() {
        "folder" => open_folder(&p),
        "editor" => open_editor(&p, editor_id.as_deref().unwrap_or("vscode"), editor_cmd.as_deref().unwrap_or("")),
        "vscode" => open_editor(&p, "vscode", ""),
        "terminal" => {
            if p.is_file() {
                match p.parent() {
                    Some(dir) => open_terminal(dir),
                    None => Err("无法确定所在文件夹".to_string()),
                }
            } else {
                open_terminal(&p)
            }
        }
        "open" => open_default(&p),
        "reveal" => reveal_path(&p),
        "quicklook" => quick_look(&p),
        _ => Err(format!("不支持的打开方式：{kind}")),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            app_version,
            open_in,
            git::open_repo,
            git::current_repo,
            git::repo_status,
            git::repo_log,
            git::search_repo,
            git::search_all_commits,
            git::file_diff,
            git::commit_files,
            git::commit_diff,
            git::show_file_at_commit,
            git::stage_files,
            git::unstage_files,
            git::stage_hunk,
            git::unstage_hunk,
            git::discard_file,
            git::discard_hunk,
            git::rollback_commit_file,
            git::rollback_commit_hunk,
            git::compare_file,
            git::ignore_paths,
            git::stop_tracking,
            git::remove_paths,
            git::reset_paths,
            git::commit,
            git::head_message,
            git::undo_last_commit,
            git::create_branch,
            git::delete_branches,
            git::create_tag,
            git::create_patch,
            git::reset_to_commit,
            git::revert_commit,
            git::cherry_pick_commit,
            git::checkout_commit,
            git::checkout_branch,
            git::branches,
            git::tags,
            git::stashes,
            git::stash_files,
            git::stash_diff,
            git::stash_save,
            git::stash_apply,
            git::stash_pop,
            git::stash_drop,
            git::fetch,
            git::fetch_repo,
            git::pull,
            git::push,
            git::divergence_info,
            git::commit_pushed_info,
            git::rebase_continue,
            git::rebase_abort,
            git::merge_continue,
            git::abort_merge,
            git::merge_branch,
            git::rebase_onto,
            git::clone_repo,
            git::check_repo,
            git::repo_badges,
            git::scan_repos,
            git::pull_repos,
            git::init_repo,
            git::remote_info,
            git::remote_web_url,
            git::save_credential,
        ])
        // Windows 自定义标题栏：tauri.windows.conf.json 里的 decorations:false 是编译期
        // 注入 generate_context! 的，已编译的二进制（或 build script 未重跑时）仍带原生标题栏。
        // 启动时强制去掉装饰作为兜底，保证工具栏（含最小化 / 最大化 / 关闭）是唯一标题栏。
        .setup(|app| {
            if std::env::consts::OS == "windows" {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.set_decorations(false);
                    // 无边框窗口默认没有阴影，Windows 11 上开启阴影与圆角
                    let _ = win.set_shadow(true);
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_in_rejects_missing_path() {
        let err = open_in("folder".into(), "/definitely/not/here-gitdesk".into(), None, None).unwrap_err();
        assert!(err.contains("路径不存在"));
    }

    #[test]
    fn open_in_rejects_unknown_kind() {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        let err = open_in("weird".into(), dir, None, None).unwrap_err();
        assert!(err.contains("不支持的打开方式"));
    }
}