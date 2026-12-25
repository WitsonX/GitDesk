use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const NET_TIMEOUT_SECS: u64 = 30;
const CLONE_TIMEOUT_SECS: u64 = 300;

pub struct AppState {
    pub repo: Mutex<Option<PathBuf>>,
}

impl AppState {
    pub fn new() -> Self {
        Self { repo: Mutex::new(None) }
    }
}

#[cfg(target_os = "windows")]
fn git_command() -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("git");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(not(target_os = "windows"))]
fn git_command() -> Command {
    Command::new("git")
}

fn run_git(repo: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut cmd = git_command();
    cmd.arg("-c").arg("core.quotepath=false");
    if let Some(p) = repo {
        cmd.arg("-C").arg(p);
    }
    cmd.args(args);
    let out = cmd.output().map_err(|e| format!("无法启动 git：{e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn repo_path(state: &AppState) -> Result<PathBuf, String> {
    state.repo.lock().unwrap().clone().ok_or_else(|| "尚未打开仓库".to_string())
}

fn friendly_net_error(stderr: &str) -> String {
    let s = stderr.trim();
    let lower = s.to_lowercase();
    let auth = lower.contains("could not read username")
        || lower.contains("could not read password")
        || lower.contains("terminal prompts disabled")
        || lower.contains("authentication failed")
        || lower.contains("invalid username or password")
        || lower.contains("returned error: 401");
    if auth {
        return "远端需要登录：请在仓库右键菜单选「远端登录…」保存账号密码后重试，或把远程地址改为 SSH".to_string();
    }
    if lower.contains("permission denied (publickey)") || lower.contains("host key verification failed") {
        return "SSH 认证失败：请确认本机已配置该远端的 SSH 密钥并信任主机".to_string();
    }
    if lower.contains("already exists and is not an empty directory") {
        return "目标路径已存在且不是空文件夹：请换一个新路径，或选择空文件夹".to_string();
    }
    if lower.contains("could not resolve host")
        || lower.contains("failed to connect")
        || lower.contains("couldn't connect to server")
        || lower.contains("connection refused")
        || lower.contains("operation timed out")
        || lower.contains("connection timed out")
    {
        return "无法连接远端：请检查网络和远程地址".to_string();
    }
    s.to_string()
}

fn run_git_net(repo: Option<&Path>, args: &[&str], timeout_secs: u64) -> Result<String, String> {
    let mut cmd = git_command();
    cmd.arg("-c").arg("core.quotepath=false");
    if let Some(p) = repo {
        cmd.arg("-C").arg(p);
    }
    cmd.args(args);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        cmd.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("无法启动 git：{e}"))?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("操作超时（{timeout_secs} 秒）：网络不可达或需要登录凭据"));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("git 执行失败：{e}")),
        }
    }
    let out = child.wait_with_output().map_err(|e| format!("读取 git 输出失败：{e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(friendly_net_error(&String::from_utf8_lossy(&out.stderr)))
    }
}

async fn run_git_net_async(repo: Option<PathBuf>, args: Vec<String>, timeout_secs: u64) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        run_git_net(repo.as_deref(), &refs, timeout_secs)
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?
}

#[derive(Serialize)]
pub struct RepoSummary {
    pub path: String,
    pub name: String,
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub changes: usize,
    pub merging: bool,
}

fn summarize(repo: &Path) -> Result<RepoSummary, String> {
    let top = run_git(Some(repo), &["rev-parse", "--show-toplevel"])?;
    let top = top.trim();
    let top_path = Path::new(top);
    let name = top_path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| top.to_string());
    let branch = run_git(Some(top_path), &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default().trim().to_string();

    let (ahead, behind) = match run_git(Some(top_path), &["rev-list", "--left-right", "--count", "@{u}...HEAD"]) {
        Ok(s) => {
            let mut it = s.split_whitespace();
            let b = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let a = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            (a, b)
        }
        Err(_) => (0, 0),
    };

    let status = run_git(Some(top_path), &["status", "--porcelain"])?;
    let changes = status.lines().filter(|l| !l.trim().is_empty()).count();
    let merging = top_path.join(".git").join("MERGE_HEAD").exists();

    Ok(RepoSummary { path: top.to_string(), name, branch, ahead, behind, changes, merging })
}

#[tauri::command]
pub fn open_repo(path: String, state: tauri::State<AppState>) -> Result<RepoSummary, String> {
    let p = PathBuf::from(&path);
    let summary = summarize(&p)?;
    *state.repo.lock().unwrap() = Some(PathBuf::from(&summary.path));
    Ok(summary)
}

#[tauri::command]
pub fn current_repo(state: tauri::State<AppState>) -> Option<RepoSummary> {
    let guard = state.repo.lock().unwrap();
    guard.as_ref().and_then(|p| summarize(p).ok())
}

#[derive(Serialize)]
pub struct FileEntry {
    pub path: String,
    pub x: char,
    pub y: char,
}

#[tauri::command]
pub fn repo_status(state: tauri::State<AppState>) -> Result<Vec<FileEntry>, String> {
    let repo = repo_path(&state)?;
    let out = run_git(Some(&repo), &["status", "--porcelain"])?;
    let mut entries = Vec::new();
    for line in out.lines() {
        if line.len() < 4 { continue; }
        let x = line.chars().next().unwrap_or(' ');
        let y = line.chars().nth(1).unwrap_or(' ');
        let mut path = line[3..].to_string();
        if let Some(pos) = path.find(" -> ") {
            path = path[pos + 4..].to_string();
        }
        let path = path.trim_matches('"').to_string();
        entries.push(FileEntry { path, x, y });
    }
    Ok(entries)
}

#[derive(Serialize)]
pub struct CommitInfo {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub parents: Vec<String>,
    pub refs: String,
}

fn is_empty_repo_error(s: &str) -> bool {
    let l = s.to_lowercase();
    l.contains("does not have any commits yet")
        || l.contains("bad default revision 'head'")
        || l.contains("unknown revision or path not in the working tree")
}

fn read_log(repo: &Path, limit: u32) -> Result<Vec<CommitInfo>, String> {
    let n = limit.to_string();
    let fmt = "%H%x1f%h%x1f%an%x1f%at%x1f%s%x1f%P%x1f%D";
    let out = match run_git(Some(repo), &["log", "-n", &n, &format!("--pretty=format:{fmt}")]) {
        Ok(out) => out,
        Err(e) if is_empty_repo_error(&e) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut commits = Vec::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        if f.len() < 7 { continue; }
        commits.push(CommitInfo {
            hash: f[0].to_string(),
            short: f[1].to_string(),
            author: f[2].to_string(),
            date: f[3].to_string(),
            subject: f[4].to_string(),
            parents: f[5].split_whitespace().map(|s| s.to_string()).collect(),
            refs: f[6].to_string(),
        });
    }
    Ok(commits)
}

#[tauri::command]
pub fn repo_log(limit: u32, state: tauri::State<AppState>) -> Result<Vec<CommitInfo>, String> {
    let repo = repo_path(&state)?;
    read_log(&repo, limit)
}

#[tauri::command]
pub fn file_diff(path: String, staged: bool, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    let mut args = vec!["diff", "--no-color"];
    if staged { args.push("--cached"); }
    args.push("--");
    args.push(&path);
    run_git(Some(&repo), &args)
}

fn first_parent(repo: &Path, hash: &str) -> Result<Option<String>, String> {
    let out = run_git(Some(repo), &["rev-list", "--parents", "-n", "1", hash])?;
    Ok(out.split_whitespace().nth(1).map(|s| s.to_string()))
}

#[tauri::command]
pub fn commit_files(hash: String, state: tauri::State<AppState>) -> Result<Vec<FileEntry>, String> {
    let repo = repo_path(&state)?;
    let out = match first_parent(&repo, &hash)? {
        Some(p) => run_git(Some(&repo), &["diff", "--name-status", "--no-color", &p, &hash])?,
        None => run_git(Some(&repo), &["diff-tree", "--no-commit-id", "--name-status", "-r", "--root", &hash])?,
    };
    let mut entries = Vec::new();
    for line in out.lines() {
        if line.trim().is_empty() { continue; }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 2 { continue; }
        let x = f[0].chars().next().unwrap_or('M');
        let path = f[f.len() - 1].trim_matches('"').to_string();
        entries.push(FileEntry { path, x, y: ' ' });
    }
    Ok(entries)
}

#[tauri::command]
pub fn commit_diff(hash: String, path: String, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    match first_parent(&repo, &hash)? {
        Some(p) => run_git(Some(&repo), &["diff", "--no-color", &p, &hash, "--", &path]),
        None => run_git(Some(&repo), &["show", "--format=", "--no-color", &hash, "--", &path]),
    }
}

#[tauri::command]
pub fn stage_files(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    let mut args = vec!["add", "--"];
    for p in &paths { args.push(p); }
    run_git(Some(&repo), &args)?;
    Ok(())
}

#[tauri::command]
pub fn unstage_files(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    let mut args = vec!["restore", "--staged", "--"];
    for p in &paths { args.push(p); }
    run_git(Some(&repo), &args)?;
    Ok(())
}

#[tauri::command]
pub fn commit(message: String, amend: bool, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    if message.trim().is_empty() { return Err("提交信息不能为空".to_string()); }
    let mut args = vec!["commit", "-m", &message];
    if amend { args.push("--amend"); }
    run_git(Some(&repo), &args)?;
    let hash = run_git(Some(&repo), &["rev-parse", "--short", "HEAD"])?;
    Ok(hash.trim().to_string())
}

#[tauri::command]
pub fn head_message(state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    let out = run_git(Some(&repo), &["log", "-1", "--pretty=format:%B"])?;
    Ok(out.trim_end().to_string())
}

#[derive(Serialize)]
pub struct BranchInfo {
    pub name: String,
    pub kind: String,
    pub current: bool,
}

#[tauri::command]
pub fn branches(state: tauri::State<AppState>) -> Result<Vec<BranchInfo>, String> {
    let repo = repo_path(&state)?;
    let fmt = "%(refname:short)%09%(objectname)%09%(HEAD)";
    let mut result = Vec::new();
    for (refdir, kind) in [("refs/heads", "local"), ("refs/remotes", "remote")] {
        let out = run_git(Some(&repo), &["for-each-ref", refdir, &format!("--format={fmt}")])?;
        for line in out.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 3 { continue; }
            let name = f[0].to_string();
            if name.ends_with("/HEAD") { continue; }
            result.push(BranchInfo { name, kind: kind.to_string(), current: f[2].trim() == "*" });
        }
    }
    Ok(result)
}

#[tauri::command]
pub fn tags(state: tauri::State<AppState>) -> Result<Vec<String>, String> {
    let repo = repo_path(&state)?;
    let out = run_git(Some(&repo), &["tag", "--sort=-creatordate"])?;
    Ok(out.lines().map(|s| s.to_string()).filter(|s| !s.is_empty()).collect())
}

#[tauri::command]
pub fn stashes(state: tauri::State<AppState>) -> Result<Vec<String>, String> {
    let repo = repo_path(&state)?;
    let out = run_git(Some(&repo), &["stash", "list", "--pretty=format:%s"])?;
    Ok(out.lines().map(|s| s.to_string()).filter(|s| !s.is_empty()).collect())
}

#[tauri::command]
pub async fn fetch(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    run_git_net_async(Some(repo), vec!["fetch".into(), "--all".into(), "--prune".into()], NET_TIMEOUT_SECS).await
}

#[tauri::command]
pub async fn pull(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    run_git_net_async(Some(repo), vec!["pull".into()], NET_TIMEOUT_SECS).await
}

#[tauri::command]
pub async fn push(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    run_git_net_async(Some(repo), vec!["push".into()], NET_TIMEOUT_SECS).await
}

#[derive(Serialize)]
pub struct RemoteInfo {
    pub url: String,
    pub protocol: String,
    pub host: String,
    pub username: String,
}

fn parse_remote_url(url: &str) -> RemoteInfo {
    let mut info = RemoteInfo {
        url: url.to_string(),
        protocol: String::new(),
        host: String::new(),
        username: String::new(),
    };
    if let Some(idx) = url.find("://") {
        let scheme = &url[..idx];
        let rest = &url[idx + 3..];
        let auth_end = rest.find('/').unwrap_or(rest.len());
        let authority = &rest[..auth_end];
        let (userinfo, hostport) = match authority.rfind('@') {
            Some(i) => (&authority[..i], &authority[i + 1..]),
            None => ("", authority),
        };
        info.protocol = scheme.to_string();
        info.host = hostport.to_string();
        info.username = userinfo.split(':').next().unwrap_or("").to_string();
        return info;
    }
    if let Some(at) = url.find('@') {
        if let Some(colon) = url[at..].find(':') {
            info.protocol = "ssh".to_string();
            info.username = url[..at].to_string();
            info.host = url[at + 1..at + colon].to_string();
        }
    }
    info
}

#[tauri::command]
pub fn remote_info(path: String) -> Result<RemoteInfo, String> {
    let out = run_git(Some(Path::new(&path)), &["config", "--get", "remote.origin.url"])?;
    let url = out.trim();
    if url.is_empty() {
        return Err("当前仓库没有名为 origin 的远端".to_string());
    }
    Ok(parse_remote_url(url))
}

#[tauri::command]
pub fn save_credential(protocol: String, host: String, username: String, password: String) -> Result<(), String> {
    if !protocol.eq_ignore_ascii_case("http") && !protocol.eq_ignore_ascii_case("https") {
        return Err("仅支持保存 HTTP(S) 远端凭据".to_string());
    }
    if host.trim().is_empty() { return Err("远端主机为空".to_string()); }
    if username.trim().is_empty() { return Err("用户名不能为空".to_string()); }
    if password.is_empty() { return Err("密码/令牌不能为空".to_string()); }

    let configured = run_git(None, &["config", "--get-all", "credential.helper"]).unwrap_or_default();
    let has_helper = configured.lines().any(|l| !l.trim().is_empty());
    let mut cmd = git_command();
    if !has_helper {
        #[cfg(target_os = "macos")]
        cmd.args(["-c", "credential.helper=osxkeychain"]);
        #[cfg(target_os = "windows")]
        cmd.args(["-c", "credential.helper=manager"]);
        #[cfg(all(unix, not(target_os = "macos")))]
        cmd.args(["-c", "credential.helper=libsecret"]);
    }
    cmd.args(["credential", "approve"]);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("无法启动 git：{e}"))?;
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().ok_or_else(|| "无法写入 git 标准输入".to_string())?;
        writeln!(stdin, "protocol={}", protocol.to_lowercase()).map_err(|e| format!("写入凭据失败：{e}"))?;
        writeln!(stdin, "host={}", host.trim()).map_err(|e| format!("写入凭据失败：{e}"))?;
        writeln!(stdin, "username={}", username.trim()).map_err(|e| format!("写入凭据失败：{e}"))?;
        writeln!(stdin, "password={}", password).map_err(|e| format!("写入凭据失败：{e}"))?;
        writeln!(stdin).map_err(|e| format!("写入凭据失败：{e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("保存凭据失败：{e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("保存凭据失败：{}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

#[tauri::command]
pub fn abort_merge(state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    run_git(Some(&repo), &["merge", "--abort"])
}

#[tauri::command]
pub async fn clone_repo(url: String, dest: String) -> Result<RepoSummary, String> {
    if url.trim().is_empty() { return Err("源 URL 不能为空".to_string()); }
    if dest.trim().is_empty() { return Err("目标路径不能为空".to_string()); }
    let dest_path = Path::new(&dest);
    if dest_path.exists() {
        let empty = dest_path.is_dir()
            && std::fs::read_dir(dest_path).map(|mut d| d.next().is_none()).unwrap_or(false);
        if !empty {
            return Err("目标路径已存在且不是空文件夹：请换一个新路径，或选择空文件夹".to_string());
        }
    }
    let dest2 = dest.clone();
    run_git_net_async(None, vec!["clone".into(), url, dest], CLONE_TIMEOUT_SECS).await?;
    tauri::async_runtime::spawn_blocking(move || summarize(Path::new(&dest2)))
        .await
        .map_err(|e| format!("任务执行失败：{e}"))?
}

#[derive(Serialize)]
pub struct RepoBadges {
    pub path: String,
    pub changes: u32,
    pub ahead: u32,
    pub behind: u32,
}

fn parse_badges(out: &str) -> (u32, u32, u32) {
    let mut changes = 0;
    let mut ahead = 0;
    let mut behind = 0;
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for tok in rest.split_whitespace() {
                if let Some(n) = tok.strip_prefix('+') { ahead = n.parse().unwrap_or(0); }
                if let Some(n) = tok.strip_prefix('-') { behind = n.parse().unwrap_or(0); }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") || line.starts_with("? ") {
            changes += 1;
        }
    }
    (changes, ahead, behind)
}

#[tauri::command]
pub async fn repo_badges(paths: Vec<String>) -> Result<Vec<RepoBadges>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut list = Vec::new();
        for p in paths {
            let repo = PathBuf::from(&p);
            if !repo.is_dir() { continue; }
            let Ok(out) = run_git(Some(&repo), &["status", "--porcelain=v2", "--branch"]) else { continue; };
            let (changes, ahead, behind) = parse_badges(&out);
            list.push(RepoBadges { path: p, changes, ahead, behind });
        }
        Ok(list)
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?
}

#[tauri::command]
pub fn check_repo(path: String, _state: tauri::State<AppState>) -> Result<bool, String> {
    let p = PathBuf::from(&path);
    if !p.is_dir() { return Err("不是文件夹".to_string()); }
    Ok(summarize(&p).is_ok())
}

#[derive(Serialize)]
pub struct ScannedRepo {
    pub path: String,
    pub rel: String,
    pub name: String,
    pub branch: String,
}

fn scan_repos_into(root: &Path, dir: &Path, out: &mut Vec<ScannedRepo>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return; };
    let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    dirs.sort();
    for p in dirs {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue; };
        if name.starts_with('.') || name == "node_modules" { continue; }
        let Ok(md) = std::fs::symlink_metadata(&p) else { continue; };
        if !md.is_dir() || md.file_type().is_symlink() { continue; }
        if p.join(".git").exists() {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let branch = run_git(Some(&p), &["symbolic-ref", "--short", "HEAD"])
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            out.push(ScannedRepo {
                path: p.to_string_lossy().into_owned(),
                rel,
                name: name.to_string(),
                branch,
            });
        } else {
            scan_repos_into(root, &p, out);
        }
    }
}

#[tauri::command]
pub fn scan_repos(root: String) -> Result<Vec<ScannedRepo>, String> {
    let root_path = PathBuf::from(&root);
    if !root_path.is_dir() { return Ok(Vec::new()); }
    let mut out = Vec::new();
    scan_repos_into(&root_path, &root_path, &mut out);
    Ok(out)
}

#[derive(Serialize)]
pub struct PullResult {
    pub path: String,
    pub ok: bool,
    pub error: String,
}

fn pull_repo_path(p: &str) -> PullResult {
    let repo = PathBuf::from(p);
    if !repo.is_dir() {
        return PullResult { path: p.to_string(), ok: false, error: "目录不存在".to_string() };
    }
    match run_git_net(Some(&repo), &["pull"], NET_TIMEOUT_SECS) {
        Ok(_) => PullResult { path: p.to_string(), ok: true, error: String::new() },
        Err(e) => PullResult { path: p.to_string(), ok: false, error: e },
    }
}

#[tauri::command]
pub async fn pull_repos(paths: Vec<String>) -> Result<Vec<PullResult>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths.iter().map(|p| pull_repo_path(p)).collect()
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))
}

#[tauri::command]
pub fn init_repo(path: String, branch: String) -> Result<RepoSummary, String> {
    if path.trim().is_empty() { return Err("目标路径不能为空".to_string()); }
    let p = Path::new(&path);
    std::fs::create_dir_all(p).map_err(|e| format!("无法创建目录：{e}"))?;
    let b = if branch.trim().is_empty() { "main" } else { branch.trim() };
    run_git(Some(p), &["init", "-b", b])?;
    summarize(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gitdesk-test-{}-{}", std::process::id(), label));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let g = |args: &[&str]| run_git(Some(&dir), args).unwrap();
        g(&["init", "-b", "main"]);
        g(&["config", "user.email", "t@t.t"]);
        g(&["config", "user.name", "Tester"]);
        std::fs::write(dir.join("a.txt"), "hello\n").unwrap();
        g(&["add", "."]);
        g(&["commit", "-m", "init: first"]);
        std::fs::write(dir.join("a.txt"), "hello\nworld\n").unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        g(&["add", "b.txt"]);
        dir
    }

    #[test]
    fn status_splits_staged_unstaged_untracked() {
        let dir = temp_repo("status");
        let out = run_git(Some(&dir), &["status", "--porcelain"]).unwrap();
        assert!(out.contains("M  a.txt") || out.contains(" M a.txt"));
        assert!(out.contains("A  b.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn log_parses_fields() {
        let dir = temp_repo("log");
        let fmt = "%H%x1f%h%x1f%an%x1f%at%x1f%s%x1f%P%x1f%D";
        let out = run_git(Some(&dir), &["log", "-n", "5", &format!("--pretty=format:{fmt}")]).unwrap();
        let line = out.lines().next().unwrap();
        let f: Vec<&str> = line.split('\u{1f}').collect();
        assert_eq!(f.len(), 7);
        assert_eq!(f[2], "Tester");
        assert_eq!(f[4], "init: first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn diff_and_commit_flow() {
        let dir = temp_repo("diff");
        let diff = run_git(Some(&dir), &["diff", "--no-color", "--", "a.txt"]).unwrap();
        assert!(diff.contains("+world"));
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "feat: second"]).unwrap();
        let subject = run_git(Some(&dir), &["log", "-1", "--pretty=format:%s"]).unwrap();
        assert_eq!(subject, "feat: second");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn summarize_reports_branch_and_changes() {
        let dir = temp_repo("summarize");
        let s = summarize(&dir).unwrap();
        assert_eq!(s.branch, "main");
        assert!(s.changes >= 2);
        assert!(!s.merging);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_repos_finds_nested_and_skips_node_modules() {
        let root = std::env::temp_dir().join(format!("gitdesk-test-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let deep = root.join("a/b/deep-repo");
        let web = root.join("web");
        let dep = root.join("node_modules/dep");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(&web).unwrap();
        std::fs::create_dir_all(&dep).unwrap();
        for p in [&deep, &web, &dep] {
            run_git(Some(p), &["init", "-b", "main"]).unwrap();
        }
        let list = scan_repos(root.to_string_lossy().into_owned()).unwrap();
        let rels: Vec<&str> = list.iter().map(|r| r.rel.as_str()).collect();
        assert_eq!(rels, vec!["a/b/deep-repo", "web"]);
        assert!(list.iter().all(|r| !r.name.is_empty()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_repos_stops_at_repo_boundary() {
        let root = std::env::temp_dir().join(format!("gitdesk-test-scan-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let outer = root.join("outer");
        let inner = outer.join("sub-repo");
        std::fs::create_dir_all(&inner).unwrap();
        for p in [&outer, &inner] {
            run_git(Some(p), &["init", "-b", "main"]).unwrap();
        }
        let list = scan_repos(root.to_string_lossy().into_owned()).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].rel, "outer");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pull_result_reports_failure_per_repo() {
        let dir = temp_repo("pull");
        let r = pull_repo_path(&dir.to_string_lossy());
        assert!(!r.ok);
        assert!(!r.error.is_empty());
        let missing = pull_repo_path("/definitely/not/here-gitdesk");
        assert!(!missing.ok);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_remote_url_variants() {
        let h = parse_remote_url("http://117.72.202.14:30218/tino-oa/tino-cloud-frontend.git");
        assert_eq!(h.protocol, "http");
        assert_eq!(h.host, "117.72.202.14:30218");
        assert_eq!(h.username, "");

        let u = parse_remote_url("https://alice:secret@git.example.com/team/app.git");
        assert_eq!(u.protocol, "https");
        assert_eq!(u.host, "git.example.com");
        assert_eq!(u.username, "alice");

        let s = parse_remote_url("git@github.com:org/repo.git");
        assert_eq!(s.protocol, "ssh");
        assert_eq!(s.host, "github.com");
        assert_eq!(s.username, "git");
    }

    #[test]
    fn save_credential_validates_input() {
        assert!(save_credential("ssh".into(), "h".into(), "u".into(), "p".into()).is_err());
        assert!(save_credential("http".into(), "h".into(), "".into(), "p".into()).is_err());
        assert!(save_credential("http".into(), "h".into(), "u".into(), "".into()).is_err());
    }

    #[test]
    fn network_errors_are_translated() {
        let auth = friendly_net_error("fatal: could not read Username for 'http://x': terminal prompts disabled");
        assert!(auth.contains("远端需要登录"), "实际：{auth}");
        let ssh = friendly_net_error("git@host: Permission denied (publickey).");
        assert!(ssh.contains("SSH 认证失败"), "实际：{ssh}");
        let conn = friendly_net_error("fatal: unable to access 'http://x': Failed to connect");
        assert!(conn.contains("无法连接远端"), "实际：{conn}");
        let exists = friendly_net_error("fatal: destination path '/x' already exists and is not an empty directory.");
        assert!(exists.contains("目标路径"), "实际：{exists}");
        assert_eq!(friendly_net_error("fatal: something else"), "fatal: something else");
    }

    #[test]
    fn badges_parse_porcelain_v2() {
        let out = "# branch.oid abc\n# branch.head main\n# branch.ab +2 -3\n1 .M N... 100644 100644 100644 a b file.txt\n2 R. N... 100644 100644 100644 a b R100 new.txt\told.txt\n? untracked.txt\n! ignored.txt\n";
        assert_eq!(parse_badges(out), (3, 2, 3));
        assert_eq!(parse_badges("# branch.head main\n"), (0, 0, 0));
        assert_eq!(parse_badges(""), (0, 0, 0));
    }

    #[test]
    fn empty_repo_log_is_empty_not_error() {
        let dir = std::env::temp_dir().join(format!("gitdesk-test-{}-empty", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run_git(Some(&dir), &["init", "-b", "main"]).unwrap();
        let commits = read_log(&dir, 50).unwrap();
        assert!(commits.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn network_command_times_out() {
        let start = Instant::now();
        let err = run_git_net(None, &["-c", "alias.hang=!sleep 10", "hang"], 1).unwrap_err();
        assert!(err.contains("超时"), "超时错误信息不匹配：{err}");
        assert!(start.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn summarize_rejects_plain_directory() {
        let dir = std::env::temp_dir().join(format!("gitdesk-test-{}-plain", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(summarize(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn branches_format_parses_with_tab() {
        let dir = temp_repo("branches");
        run_git(Some(&dir), &["branch", "feature/x"]).unwrap();
        let fmt = "%(refname:short)%09%(objectname)%09%(HEAD)";
        let out = run_git(Some(&dir), &["for-each-ref", "refs/heads", &format!("--format={fmt}")]).unwrap();
        let mut names = Vec::new();
        let mut current = None;
        for line in out.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            assert_eq!(f.len(), 3, "for-each-ref 必须用 %09 分隔出 3 段");
            names.push(f[0].to_string());
            if f[2].trim() == "*" { current = Some(f[0].to_string()); }
        }
        assert!(names.contains(&"main".to_string()));
        assert!(names.contains(&"feature/x".to_string()));
        assert_eq!(current.as_deref(), Some("main"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_handles_unicode_paths() {
        let dir = temp_repo("unicode");
        std::fs::write(dir.join("说明.md"), "中文内容\n").unwrap();
        let out = run_git(Some(&dir), &["status", "--porcelain"]).unwrap();
        assert!(out.contains("说明.md"), "中文路径应原样输出，实际：{out}");
        assert!(!out.contains("\\350"), "不应出现八进制转义");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn commit_files_and_diff_use_first_parent() {
        let dir = temp_repo("commitfiles");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let hash = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let hash = hash.trim();
        let parents = run_git(Some(&dir), &["rev-list", "--parents", "-n", "1", hash]).unwrap();
        let p = parents.split_whitespace().nth(1).unwrap();
        let files = run_git(Some(&dir), &["diff", "--name-status", "--no-color", p, hash]).unwrap();
        assert!(files.contains("a.txt"), "应列出本次提交改动的文件：{files}");
        let diff = run_git(Some(&dir), &["diff", "--no-color", p, hash, "--", "a.txt"]).unwrap();
        assert!(diff.contains("+world"), "应能取到该提交里某文件的 diff");
        let _ = std::fs::remove_dir_all(&dir);
    }
}