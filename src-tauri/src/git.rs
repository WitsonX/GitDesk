use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const NET_TIMEOUT_SECS: u64 = 30;
const CLONE_TIMEOUT_SECS: u64 = 300;

pub struct AppState {
    pub repo: Mutex<Option<PathBuf>>,
    pub open_seq: AtomicU64,
    // 提交历史的「当前分支线」装饰数据缓存：翻页/二次切换时复用，避免重复 spawn 多次 git。
    // 用 Arc 包裹以便 clone 进 spawn_blocking 闭包（State 的引用不是 'static，无法直接移入）。
    pub log_deco: Arc<Mutex<Option<LogDecoCache>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            repo: Mutex::new(None),
            open_seq: AtomicU64::new(0),
            log_deco: Arc::new(Mutex::new(None)),
        }
    }
}

/// 提交历史装饰信息缓存（当前分支线成员集合与是否在当前筛选范围内）。
/// 这些数据与 skip 无关、只随 HEAD/引用变化，翻页期间完全稳定。
pub(crate) struct LogDecoCache {
    head: String,
    scope: String,
    order: String,
    cur: HashSet<String>,
    cur_line_exists: bool,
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

fn run_git_bytes(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = git_command();
    cmd.arg("-C").arg(repo);
    cmd.args(args);
    let out = cmd.output().map_err(|e| format!("无法启动 git：{e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn run_git_stdin(repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
    use std::io::Write;
    let mut cmd = git_command();
    cmd.arg("-c").arg("core.quotepath=false");
    cmd.arg("-C").arg(repo);
    cmd.args(args);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("无法启动 git：{e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).map_err(|e| format!("无法写入 git：{e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("git 执行失败：{e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn repo_path(state: &AppState) -> Result<PathBuf, String> {
    state.repo.lock().unwrap().clone().ok_or_else(|| "尚未打开仓库".to_string())
}

#[derive(Debug, Clone)]
struct NetFailure {
    code: String,
    message: String,
    detail: String,
}

impl NetFailure {
    fn new(code: &str, message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into(), detail: detail.into() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncResult {
    pub ok: bool,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl SyncResult {
    fn ok(message: impl Into<String>) -> Self {
        Self { ok: true, code: "ok".to_string(), message: message.into(), detail: None }
    }

    fn from_failure(f: NetFailure) -> Self {
        Self {
            ok: false,
            code: f.code,
            message: f.message,
            detail: if f.detail.is_empty() { None } else { Some(f.detail) },
        }
    }
}

fn sync_outcome(result: Result<String, NetFailure>) -> SyncResult {
    match result {
        Ok(m) => SyncResult::ok(m),
        Err(e) => SyncResult::from_failure(e),
    }
}

fn classify_net_failure(stderr: &str) -> NetFailure {
    let raw = stderr.trim().to_string();
    let lower = raw.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| lower.contains(n));

    if has(&[
        "could not read username",
        "could not read password",
        "terminal prompts disabled",
        "authentication failed",
        "invalid username or password",
        "returned error: 401",
        "http basic: access denied",
        "remote: unauthorized",
        "permission denied (publickey)",
        "host key verification failed",
    ]) {
        return NetFailure::new(
            "auth",
            "远端需要登录：请输入账号密码后重试，或把远程地址改为 SSH",
            raw,
        );
    }
    if has(&[
        "not possible to fast-forward",
        "need to specify how to reconcile divergent branches",
    ]) {
        return NetFailure::new(
            "diverged",
            "本地与远端已分叉，请选择「变基后同步」或「合并后同步」",
            raw,
        );
    }
    if has(&[
        "non-fast-forward",
        "fetch first",
        "updates were rejected",
        "failed to push some refs",
        "tip of your current branch is behind",
        "remote contains work that you do",
        "cannot lock ref",
    ]) {
        return NetFailure::new(
            "rejected",
            "远端有新提交，当前推送已被拒绝，请先同步远端提交",
            raw,
        );
    }
    if has(&[
        "conflict",
        "could not apply",
        "automatic merge failed",
        "fix conflicts",
        "unmerged files",
        "you have not concluded your merge",
        "you must edit all merge conflicts",
        "resolve your current index",
        "after resolving the conflicts",
        "unresolved conflict",
        "no changes - did you forget to use 'git add'",
    ]) {
        return NetFailure::new(
            "conflict",
            "存在未解决的冲突，请解决并暂存冲突文件后继续，或中止本次操作",
            raw,
        );
    }
    if has(&[
        "your local changes would be overwritten",
        "cannot pull with rebase",
        "cannot rebase",
        "please commit your changes or stash them",
        "you have unstaged changes",
        "your index contains uncommitted changes",
        "overwritten by checkout",
        "would be overwritten by merge",
    ]) {
        return NetFailure::new(
            "dirty",
            "工作区有未提交的更改，请先提交或暂存后再同步",
            raw,
        );
    }
    if has(&[
        "has no upstream branch",
        "no upstream branch",
        "no tracking information",
        "no upstream configured",
        "there is no tracking information",
    ]) {
        return NetFailure::new("no_upstream", "当前分支尚未关联远端分支，无法拉取或推送", raw);
    }
    if has(&[
        "could not resolve host",
        "failed to connect",
        "couldn't connect to server",
        "connection refused",
        "operation timed out",
        "connection timed out",
        "network is unreachable",
        "could not read from remote repository",
        "the remote end hung up unexpectedly",
    ]) {
        return NetFailure::new("network", "无法连接远端：请检查网络和远程地址", raw);
    }
    let friendly = friendly_net_error(&raw);
    NetFailure::new("other", friendly, raw)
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
    if s.contains("You are not currently on a branch") {
        return "当前处于分离 HEAD（不在任何分支上），请先切换到本地分支后再拉取".to_string();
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

fn run_git_net_raw(repo: Option<&Path>, args: &[&str], timeout_secs: u64) -> Result<String, NetFailure> {
    let mut cmd = git_command();
    cmd.arg("-c").arg("core.quotepath=false");
    if let Some(p) = repo {
        cmd.arg("-C").arg(p);
    }
    cmd.args(args);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    // 不允许 git 弹出编辑器卡住命令（merge --continue / rebase --continue 等）
    cmd.env("GIT_EDITOR", "true");
    cmd.env("GIT_SEQUENCE_EDITOR", "true");
    cmd.env("GIT_MERGE_AUTOEDIT", "no");
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        cmd.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| NetFailure::new("other", format!("无法启动 git：{e}"), ""))?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(NetFailure::new(
                        "network",
                        format!("操作超时（{timeout_secs} 秒）：网络不可达或需要登录凭据"),
                        "",
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(NetFailure::new("other", format!("git 执行失败：{e}"), "")),
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| NetFailure::new("other", format!("读取 git 输出失败：{e}"), ""))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        // rebase --continue 等命令会把错误写到 stdout，分类时合并两路输出
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        Err(classify_net_failure(&text))
    }
}

fn run_git_net(repo: Option<&Path>, args: &[&str], timeout_secs: u64) -> Result<String, String> {
    run_git_net_raw(repo, args, timeout_secs).map_err(|e| e.message)
}

// 本地操作（rebase/merge 继续或中止）也带上编辑器环境，失败时沿用同一套错误分类
fn run_git_action(repo: &Path, args: &[&str]) -> Result<String, NetFailure> {
    let mut cmd = git_command();
    cmd.arg("-c").arg("core.quotepath=false");
    cmd.arg("-C").arg(repo);
    cmd.args(args);
    cmd.env("GIT_EDITOR", "true");
    cmd.env("GIT_SEQUENCE_EDITOR", "true");
    cmd.env("GIT_MERGE_AUTOEDIT", "no");
    let out = cmd
        .output()
        .map_err(|e| NetFailure::new("other", format!("无法启动 git：{e}"), ""))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        Err(classify_net_failure(&text))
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
    pub rebasing: bool,
    pub has_remote: bool,
    pub detached: bool,
    /// 仓库状态指纹：HEAD、分支/远端/标签引用、工作区状态、合并/变基标记的摘要。
    /// 用于前端在窗口重新获得焦点时判断仓库是否被外部工具（SourceTree、终端）改动。
    pub rev: String,
}

fn repo_rev_digest(parts: &[&str]) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    for p in parts {
        p.hash(&mut h);
        0xffu8.hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

#[derive(Serialize)]
pub struct FileEntry {
    pub path: String,
    pub x: char,
    pub y: char,
}

struct StatusInfo {
    entries: Vec<FileEntry>,
    branch: String,
    detached: bool,
    ahead: u32,
    behind: u32,
    head_hash: String,
    raw: String,
}

/// git status --porcelain=v2 用 '.' 表示该侧无改动（例如未暂存修改是 ".M"），
/// 前端统一按空格判断暂存/未暂存，这里转换掉，避免把 '.' 误当成已暂存。
fn norm_xy(c: Option<char>) -> char {
    match c {
        None | Some('.') => ' ',
        Some(ch) => ch,
    }
}

fn parse_status_info(out: String) -> StatusInfo {
    let mut entries = Vec::new();
    let mut branch = String::new();
    let mut detached = false;
    let mut ahead = 0;
    let mut behind = 0;
    let mut head_hash = String::new();
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            branch = rest.to_string();
            detached = branch == "(detached)";
        } else if let Some(rest) = line.strip_prefix("# branch.oid ") {
            head_hash = rest.to_string();
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for token in rest.split_whitespace() {
                if let Some(n) = token.strip_prefix('+') { ahead = n.parse().unwrap_or(0); }
                if let Some(n) = token.strip_prefix('-') { behind = n.parse().unwrap_or(0); }
            }
        } else if let Some(path) = line.strip_prefix("? ") {
            entries.push(FileEntry { path: path.trim_matches('"').to_string(), x: '?', y: '?' });
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            let mut fields = line.splitn(9, ' ');
            fields.next();
            let xy = fields.next().unwrap_or("");
            if let Some(path) = fields.nth(6) {
                let mut path = path.to_string();
                if let Some(pos) = path.find(" -> ") { path = path[pos + 4..].to_string(); }
                let mut chars = xy.chars();
                entries.push(FileEntry {
                    path: path.trim_matches('"').to_string(),
                    x: norm_xy(chars.next()),
                    y: norm_xy(chars.next()),
                });
            }
        } else if line.starts_with("u ") {
            let mut fields = line.splitn(11, ' ');
            fields.next();
            let xy = fields.next().unwrap_or("");
            if let Some(path) = fields.nth(8) {
                let mut chars = xy.chars();
                entries.push(FileEntry {
                    path: path.trim_matches('"').to_string(),
                    x: norm_xy(chars.next()),
                    y: norm_xy(chars.next()),
                });
            }
        }
    }
    if detached { branch = "分离 HEAD".to_string(); }
    StatusInfo { entries, branch, detached, ahead, behind, head_hash, raw: out }
}

fn read_status_info(repo: &Path) -> Result<StatusInfo, String> {
    let out = run_git(Some(repo), &["status", "--porcelain=v2", "--branch", "--untracked-files=all"])?;
    Ok(parse_status_info(out))
}

fn read_status(repo: &Path) -> Result<Vec<FileEntry>, String> {
    Ok(read_status_info(repo)?.entries)
}

fn summarize_with_status(repo: &Path, status: &StatusInfo) -> Result<RepoSummary, String> {
    let top = run_git(Some(repo), &["rev-parse", "--show-toplevel"])?;
    summarize_with_status_top(status, &top)
}

fn summarize_with_status_top(status: &StatusInfo, top: &str) -> Result<RepoSummary, String> {
    let top = top.trim();
    let top_path = Path::new(top);
    let name = top_path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| top.to_string());
    // 这些读取彼此独立，并行执行，避免内网盘上串行启动多个 git 进程拖慢切换。
    let (detached_ab_res, merging, rebasing, has_remote, refs_now) = std::thread::scope(|s| {
        let h_ab = s.spawn(|| if status.detached { detached_ab(top_path) } else { (0, 0) });
        let h_merging = s.spawn(|| is_merging(top_path));
        let h_rebasing = s.spawn(|| is_rebasing(top_path));
        let h_remote = s.spawn(|| run_git(Some(top_path), &["remote"]).map(|s| !s.trim().is_empty()).unwrap_or(false));
        let h_refs = s.spawn(|| run_git(
            Some(top_path),
            &["for-each-ref", "--format=%(refname) %(objectname)", "refs/heads", "refs/remotes", "refs/tags", "refs/stash"],
        ).unwrap_or_default());
        (
            h_ab.join().unwrap_or((0, 0)),
            h_merging.join().unwrap_or(false),
            h_rebasing.join().unwrap_or(false),
            h_remote.join().unwrap_or(false),
            h_refs.join().unwrap_or_default(),
        )
    });
    let (ahead, behind) = if status.detached { detached_ab_res } else { (status.ahead, status.behind) };
    let rev = repo_rev_digest(&[
        status.head_hash.trim(),
        refs_now.trim(),
        status.raw.trim(),
        if merging { "m" } else { "" },
        if rebasing { "r" } else { "" },
    ]);
    Ok(RepoSummary {
        path: top.to_string(),
        name,
        branch: status.branch.clone(),
        ahead,
        behind,
        changes: status.entries.len(),
        merging,
        rebasing,
        has_remote,
        detached: status.detached,
        rev,
    })
}

fn summarize(repo: &Path) -> Result<RepoSummary, String> {
    let status = read_status_info(repo)?;
    summarize_with_status(repo, &status)
}

#[derive(Serialize)]
pub struct OpenRepoResult {
    pub repo: RepoSummary,
    pub entries: Vec<FileEntry>,
}

#[tauri::command]
pub async fn open_repo(path: String, state: tauri::State<'_, AppState>) -> Result<OpenRepoResult, String> {
    let seq = state.open_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let p = PathBuf::from(path);
    let opened = tauri::async_runtime::spawn_blocking(move || {
        // status（待提交文件列表 + 分支信息）与 toplevel 彼此独立，并行执行，
        // 内网盘上减少一次串行 git 进程启动，切换仓库更快。
        let (status_res, top_res) = std::thread::scope(|s| {
            let h_status = s.spawn(|| read_status_info(&p));
            let h_top = s.spawn(|| run_git(Some(&p), &["rev-parse", "--show-toplevel"]));
            (h_status.join(), h_top.join())
        });
        let status = status_res.map_err(|_| "读取仓库状态失败".to_string())??;
        let top = top_res.map_err(|_| "定位仓库根目录失败".to_string())??;
        let repo = summarize_with_status_top(&status, &top)?;
        Ok::<_, String>(OpenRepoResult { repo, entries: status.entries })
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))??;
    // 快速切换仓库时，较慢的旧请求不能把后端当前仓库改回去。
    if state.open_seq.load(Ordering::SeqCst) == seq {
        *state.repo.lock().unwrap() = Some(PathBuf::from(&opened.repo.path));
    }
    Ok(opened)
}

#[tauri::command]
pub async fn current_repo(state: tauri::State<'_, AppState>) -> Result<Option<RepoSummary>, String> {
    let repo = state.repo.lock().unwrap().clone();
    let Some(repo) = repo else { return Ok(None); };
    tauri::async_runtime::spawn_blocking(move || summarize(&repo).ok())
        .await
        .map_err(|e| format!("任务执行失败：{e}"))
}

#[tauri::command]
pub async fn repo_status(state: tauri::State<'_, AppState>) -> Result<Vec<FileEntry>, String> {
    let repo = repo_path(&state)?;
    tauri::async_runtime::spawn_blocking(move || read_status(&repo))
        .await
        .map_err(|e| format!("任务执行失败：{e}"))?
}

#[derive(Serialize, Clone)]
pub struct CommitInfo {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub parents: Vec<String>,
    pub refs: String,
    #[serde(rename = "curLine")]
    pub cur_line: bool,
    #[serde(rename = "remoteOnly")]
    pub remote_only: bool,
}

#[derive(Serialize)]
pub struct LogPage {
    pub commits: Vec<CommitInfo>,
    #[serde(rename = "curLineExists")]
    pub cur_line_exists: bool,
}

fn is_empty_repo_error(s: &str) -> bool {
    let l = s.to_lowercase();
    l.contains("does not have any commits yet")
        || l.contains("bad default revision 'head'")
        || l.contains("unknown revision or path not in the working tree")
}

#[cfg(test)]
fn read_log(repo: &Path, limit: u32, scope: &str, show_remotes: bool, order: &str) -> Result<Vec<CommitInfo>, String> {
    Ok(read_log_from(repo, 0, limit, scope, show_remotes, order)?.commits)
}

fn push_log_scope_args<'a>(repo: &Path, scope: &'a str, show_remotes: bool, args: &mut Vec<&'a str>) -> Result<(), String> {
    match scope {
        "all" | "" => {
            if show_remotes {
                args.push("--all");
            } else {
                args.push("--branches");
                args.push("HEAD");
            }
        }
        "current" | "head" => {
            args.push("HEAD");
        }
        name if name.starts_with("remote:") => {
            let rn = name.trim_start_matches("remote:").trim();
            let full = format!("refs/remotes/{rn}");
            let valid = !rn.is_empty() && run_git(Some(repo), &["check-ref-format", &full]).is_ok();
            let exists = valid && run_git(Some(repo), &["show-ref", "--verify", "--quiet", &full]).is_ok();
            if !exists {
                return Err(format!("远程分支「{rn}」不存在"));
            }
            args.push(rn);
        }
        name => {
            let n2 = name.trim();
            let n2 = n2.strip_prefix("branch:").unwrap_or(n2);
            let valid = run_git(Some(repo), &["check-ref-format", &format!("refs/heads/{n2}")]).is_ok();
            let exists = valid && run_git(Some(repo), &["show-ref", "--verify", "--quiet", &format!("refs/heads/{n2}")]).is_ok();
            if !exists {
                return Err(format!("分支「{n2}」不存在"));
            }
            args.push(n2);
        }
    }
    Ok(())
}

// 当前分支(HEAD)线：从 HEAD 沿第一父走，直到并入最新提交的第一父主线为止。
// 返回 (该线成员哈希集合, 该线是否出现在当前范围内)。与 skip 无关，保证分页间稳定。
fn cur_line(repo: &Path, scope: &str, show_remotes: bool, order: &str) -> Result<(HashSet<String>, bool), String> {
    let head_out = match run_git(Some(repo), &["rev-list", "--first-parent", "HEAD"]) {
        Ok(o) => o,
        Err(_) => return Ok((HashSet::new(), false)),
    };
    let head_chain: Vec<String> = head_out.lines().map(|s| s.to_string()).collect();
    if head_chain.is_empty() {
        return Ok((HashSet::new(), false));
    }
    let head_tip = head_chain[0].clone();
    let mut aargs: Vec<&str> = vec!["log"];
    push_log_scope_args(repo, scope, show_remotes, &mut aargs)?;
    aargs.push(if order == "date" { "--date-order" } else { "--topo-order" });
    aargs.push("-n");
    aargs.push("1");
    aargs.push("--format=%H");
    let main_chain: HashSet<String> = match run_git(Some(repo), &aargs).ok() {
        Some(out) if !out.trim().is_empty() => {
            let anchor = out.trim().to_string();
            run_git(Some(repo), &["rev-list", "--first-parent", &anchor])
                .map(|o| o.lines().map(|s| s.to_string()).collect())
                .unwrap_or_default()
        }
        _ => HashSet::new(),
    };
    let cur: HashSet<String> = head_chain
        .iter()
        .filter(|h| !main_chain.contains(*h))
        .cloned()
        .collect();
    if cur.is_empty() {
        return Ok((HashSet::new(), false));
    }
    let mut targs: Vec<&str> = vec!["log"];
    push_log_scope_args(repo, scope, show_remotes, &mut targs)?;
    targs.push(if order == "date" { "--date-order" } else { "--topo-order" });
    targs.push("-n");
    targs.push("1");
    targs.push("--format=%H");
    targs.push(&head_tip);
    let in_scope = run_git(Some(repo), &targs).map(|o| !o.trim().is_empty()).unwrap_or(false);
    Ok((cur, in_scope))
}

/// 带缓存的当前分支线计算：翻页/二次切换时，只要 HEAD 与 scope/order 不变就复用上次结果，
/// 省掉 cur_line 内部的 4~5 次 git 进程（内网盘上每次进程启动要几百毫秒）。
/// 缓存键刻意不含 show_remotes：它只影响「主线」是否纳入远程分支，对当前分支线这个
/// 纯视觉高亮的差异可忽略，却能避免切换「显示/隐藏远程」时缓存失效、白白多跑 4 次进程。
fn cur_line_cached(repo: &Path, scope: &str, show_remotes: bool, order: &str, log_deco: &Arc<Mutex<Option<LogDecoCache>>>) -> Result<(HashSet<String>, bool), String> {
    let head = run_git(Some(repo), &["rev-parse", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default();
    {
        let cache = log_deco.lock().unwrap();
        if let Some(c) = cache.as_ref() {
            if c.head == head && c.scope == scope && c.order == order {
                return Ok((c.cur.clone(), c.cur_line_exists));
            }
        }
    }
    let (cur, cur_line_exists) = cur_line(repo, scope, show_remotes, order)?;
    *log_deco.lock().unwrap() = Some(LogDecoCache {
        head,
        scope: scope.to_string(),
        order: order.to_string(),
        cur: cur.clone(),
        cur_line_exists,
    });
    Ok((cur, cur_line_exists))
}

#[cfg(test)]
fn read_log_from(repo: &Path, skip: u32, limit: u32, scope: &str, show_remotes: bool, order: &str) -> Result<LogPage, String> {
    let state = AppState::new();
    read_log_filtered(repo, skip, limit, scope, show_remotes, order, None, None, &state.log_deco)
}

fn read_log_filtered<'a>(repo: &Path, skip: u32, limit: u32, scope: &'a str, show_remotes: bool, order: &str, file: Option<&'a str>, hashes: Option<&'a [String]>, log_deco: &Arc<Mutex<Option<LogDecoCache>>>) -> Result<LogPage, String> {
    let n = limit.to_string();
    let sk = skip.to_string();
    let fmt = "%H%x1f%h%x1f%an%x1f%at%x1f%s%x1f%P%x1f%D";
    let pretty = format!("--pretty=format:{fmt}");
    let mut args: Vec<&str> = vec!["log"];
    let use_hashes = hashes.map(|hs| !hs.is_empty()).unwrap_or(false);
    if use_hashes {
        args.push("--no-walk=unsorted");
    } else {
        push_log_scope_args(repo, scope, show_remotes, &mut args)?;
        if order == "date" {
            args.push("--date-order");
        } else {
            args.push("--topo-order");
        }
    }
    // git log 带 -n/--skip 会关闭 --no-walk 退化成遍历祖先，指定哈希集合时不能传
    if !use_hashes {
        if skip > 0 {
            args.push("--skip");
            args.push(&sk);
        }
        args.push("-n");
        args.push(&n);
    }
    args.push(&pretty);
    let mut stdin_hashes = String::new();
    if use_hashes {
        // 哈希集合可能很多（如「全部在列表中显示」），走 --stdin 避免命令行长度上限
        for h in hashes.unwrap() {
            if h.is_empty() || h.len() > 64 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("提交号格式不合法".to_string());
            }
            stdin_hashes.push_str(h);
            stdin_hashes.push('\n');
        }
        args.push("--stdin");
    } else if let Some(fp) = file {
        if fp.is_empty() || fp.starts_with(':') || fp.contains('\0') {
            return Err("文件路径不合法".to_string());
        }
        args.push("--");
        args.push(fp);
    }
    let res = if use_hashes {
        run_git_stdin(repo, &args, stdin_hashes.as_bytes())
    } else {
        run_git(Some(repo), &args)
    };
    let out = match res {
        Ok(out) => out,
        Err(e) if is_empty_repo_error(&e) => return Ok(LogPage { commits: Vec::new(), cur_line_exists: false }),
        Err(e) => return Err(e),
    };
    let (cur, cur_line_exists) = if file.is_some() || use_hashes {
        (HashSet::new(), false)
    } else {
        cur_line_cached(repo, scope, show_remotes, order, log_deco).unwrap_or_default()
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
            cur_line: cur.contains(f[0]),
            remote_only: false,
        });
    }
    // 远端已有但尚未拉取到任何本地分支（且不是 HEAD）的提交，供前端淡色显示。
    // 仅当显示远程分支时才需要这个标注；隐藏远程时直接跳过，省掉 1 次遍历提交图的 rev-list。
    if !commits.is_empty() && show_remotes {
        let unpulled: HashSet<String> = {
            let mut rargs: Vec<&str> = vec!["rev-list"];
            for c in &commits {
                rargs.push(&c.hash);
            }
            rargs.push("--not");
            rargs.push("--branches");
            rargs.push("HEAD");
            run_git(Some(repo), &rargs).unwrap_or_default().lines().map(str::to_string).collect()
        };
        for c in &mut commits {
            c.remote_only = unpulled.contains(&c.hash);
        }
    }
    Ok(LogPage { commits, cur_line_exists })
}

#[tauri::command]
pub async fn repo_log(
    limit: u32,
    skip: Option<u32>,
    scope: Option<String>,
    show_remotes: Option<bool>,
    order: Option<String>,
    file: Option<String>,
    hashes: Option<Vec<String>>,
    state: tauri::State<'_, AppState>,
) -> Result<LogPage, String> {
    let repo = repo_path(&state)?;
    let scope = scope.unwrap_or_else(|| "all".to_string());
    let show_remotes = show_remotes.unwrap_or(true);
    let order = order.unwrap_or_else(|| "topo".to_string());
    let log_deco = Arc::clone(&state.log_deco);
    tauri::async_runtime::spawn_blocking(move || {
        read_log_filtered(&repo, skip.unwrap_or(0), limit, &scope, show_remotes, &order, file.as_deref(), hashes.as_deref(), &log_deco)
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?
}

#[derive(Serialize)]
pub struct SearchResults {
    pub commits: Vec<CommitInfo>,
    pub files: Vec<String>,
    #[serde(rename = "commitTotal")]
    pub commit_total: usize,
}

fn parse_search_commits(out: &str) -> Vec<CommitInfo> {
    let mut v = Vec::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        if f.len() < 7 { continue; }
        v.push(CommitInfo {
            hash: f[0].to_string(),
            short: f[1].to_string(),
            author: f[2].to_string(),
            date: f[3].to_string(),
            subject: f[4].to_string(),
            parents: f[5].split_whitespace().map(|s| s.to_string()).collect(),
            refs: f[6].to_string(),
            cur_line: false,
            remote_only: false,
        });
    }
    v
}

fn resolve_mentioned_commits(repo: &Path, q: &str) -> Vec<CommitInfo> {
    let mut found: Vec<CommitInfo> = Vec::new();
    let pretty = "--pretty=format:%H%x1f%h%x1f%an%x1f%at%x1f%s%x1f%P%x1f%D";
    // 从任意文字里提取多个提交号（哈希前缀），一次 cat-file 批量校验并按提及顺序取出
    let mut cands: Vec<String> = Vec::new();
    for tok in q.split(|c: char| !c.is_ascii_alphanumeric()) {
        let low = tok.to_lowercase();
        if low.len() >= 5 && low.len() <= 40 && low.chars().all(|c| c.is_ascii_hexdigit()) && !cands.contains(&low) {
            cands.push(low);
            if cands.len() >= 60 { break; }
        }
    }
    if !cands.is_empty() {
        let mut stdin_data = String::new();
        for c in &cands { stdin_data.push_str(c); stdin_data.push_str("^{commit}\n"); }
        if let Ok(out) = run_git_stdin(&repo, &["cat-file", "--batch-check=%(objectname) %(objecttype)"], stdin_data.as_bytes()) {
            let mut resolved: Vec<String> = Vec::new();
            for line in out.lines() {
                let mut it = line.split_whitespace();
                let h = it.next().unwrap_or("");
                let kind = it.next().unwrap_or("");
                if kind == "commit" && h.len() == 40 && !resolved.iter().any(|x| x == h) {
                    resolved.push(h.to_string());
                    if resolved.len() >= 50 { break; }
                }
            }
            if !resolved.is_empty() {
                let mut args: Vec<&str> = vec!["log", "--no-walk=unsorted", &pretty];
                for h in &resolved { args.push(h.as_str()); }
                if let Ok(out) = run_git(Some(&repo), &args) {
                    let parsed = parse_search_commits(&out);
                    for h in &resolved {
                        if let Some(c) = parsed.iter().find(|c| &c.hash == h) {
                            commits_push_unique(&mut found, c);
                        }
                    }
                }
            }
        }
    }
    found
}

fn commits_push_unique(list: &mut Vec<CommitInfo>, c: &CommitInfo) {
    if !list.iter().any(|x| x.hash == c.hash) { list.push(CommitInfo {
        hash: c.hash.clone(), short: c.short.clone(), author: c.author.clone(), date: c.date.clone(),
        subject: c.subject.clone(), parents: c.parents.clone(), refs: c.refs.clone(),
        cur_line: c.cur_line, remote_only: c.remote_only,
    }); }
}

#[tauri::command]
pub fn search_repo(query: String, state: tauri::State<AppState>) -> Result<SearchResults, String> {
    let repo = repo_path(&state)?;
    Ok(search_repo_in(&repo, query.trim()))
}

/// 搜索命中的全部提交哈希，按主题匹配、作者匹配、短哈希解析的顺序去重排列
fn search_commit_hashes(repo: &Path, q: &str) -> Vec<String> {
    let mentioned = resolve_mentioned_commits(repo, q);
    if !mentioned.is_empty() { return mentioned.into_iter().map(|c| c.hash).collect(); }
    let mut hashes: Vec<String> = Vec::new();
    let push = |list: &mut Vec<String>, h: &str| {
        let h = h.trim();
        if h.len() == 40 && h.chars().all(|c| c.is_ascii_hexdigit()) && !list.iter().any(|x| x == h) {
            list.push(h.to_string());
        }
    };
    let grep = format!("--grep={q}");
    if let Ok(out) = run_git(Some(repo), &["log", "--all", "--topo-order", "-i", "-F", &grep, "--pretty=format:%H"]) {
        for line in out.lines() { push(&mut hashes, line); }
    }
    let mut escaped = String::new();
    for ch in q.chars() {
        if ".*+?()|[]{}\\^$".contains(ch) { escaped.push('\\'); }
        escaped.push(ch);
    }
    let author_arg = format!("--author={escaped}");
    if let Ok(out) = run_git(Some(repo), &["log", "--all", "--topo-order", "-i", &author_arg, "--pretty=format:%H"]) {
        for line in out.lines() { push(&mut hashes, line); }
    }
    let lower = q.to_lowercase();
    if lower.len() >= 4 && lower.len() <= 40 && lower.chars().all(|c| c.is_ascii_hexdigit()) {
        let spec = format!("{lower}^{{commit}}");
        if let Ok(h) = run_git(Some(repo), &["rev-parse", "--verify", "--quiet", &spec]) {
            push(&mut hashes, &h);
        }
    }
    hashes
}

fn preview_commits(repo: &Path, hashes: &[String]) -> Vec<CommitInfo> {
    if hashes.is_empty() { return Vec::new(); }
    let pretty = "--pretty=format:%H%x1f%h%x1f%an%x1f%at%x1f%s%x1f%P%x1f%D";
    let mut args: Vec<&str> = vec!["log", "--no-walk=unsorted", pretty];
    for h in hashes { args.push(h.as_str()); }
    match run_git(Some(repo), &args) {
        Ok(out) => {
            let parsed = parse_search_commits(&out);
            hashes.iter().filter_map(|h| parsed.iter().find(|c| &c.hash == h).cloned()).collect()
        }
        Err(_) => Vec::new(),
    }
}

#[tauri::command]
pub fn search_all_commits(query: String, state: tauri::State<AppState>) -> Result<Vec<String>, String> {
    let repo = repo_path(&state)?;
    let q = query.trim();
    if q.is_empty() || q.contains('\0') || q.len() > 300 { return Ok(Vec::new()); }
    Ok(search_commit_hashes(&repo, q))
}

const SEARCH_PREVIEW_COMMITS: usize = 10;

fn search_repo_in(repo: &Path, q: &str) -> SearchResults {
    if q.is_empty() || q.contains('\0') || q.len() > 300 {
        return SearchResults { commits: Vec::new(), files: Vec::new(), commit_total: 0 };
    }
    let hashes = search_commit_hashes(repo, q);
    let commit_total = hashes.len();
    let preview_n = hashes.len().min(SEARCH_PREVIEW_COMMITS);
    let commits = preview_commits(repo, &hashes[..preview_n]);

    let ql = q.to_lowercase();
    let mut files: Vec<String> = Vec::new();
    if let Ok(bytes) = run_git_bytes(repo, &["ls-files", "-co", "--exclude-standard", "-z"]) {
        let s = String::from_utf8_lossy(&bytes);
        let mut matched: Vec<&str> = s.split('\0').filter(|p| !p.is_empty() && p.to_lowercase().contains(&ql)).collect();
        matched.sort_by(|a, b| {
            let an = a.rsplit('/').next().unwrap_or(a).to_lowercase();
            let bn = b.rsplit('/').next().unwrap_or(b).to_lowercase();
            let am = an.contains(&ql);
            let bm = bn.contains(&ql);
            bm.cmp(&am).then(a.len().cmp(&b.len())).then_with(|| a.cmp(b))
        });
        files = matched.into_iter().take(20).map(|s| s.to_string()).collect();
    }
    SearchResults { commits, files, commit_total }
}

fn ctx_flag(context: Option<u32>) -> String {
    format!("--unified={}", context.unwrap_or(3))
}

#[tauri::command]
pub fn file_diff(path: String, staged: bool, context: Option<u32>, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    let flag = ctx_flag(context);
    let mut args = vec!["diff", "--no-color", flag.as_str()];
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
pub fn commit_diff(hash: String, path: String, context: Option<u32>, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    commit_patch(&repo, &hash, &path, context)
}

fn file_at_commit_to_temp(repo: &Path, hash: &str, path: &str) -> Result<PathBuf, String> {
    let spec = format!("{hash}:{path}");
    let bytes = run_git_bytes(repo, &["show", &spec])
        .map_err(|_| "该提交中不存在此文件（可能已被删除或重命名）".to_string())?;
    let dir = std::env::temp_dir().join("GitDesk");
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建临时目录：{e}"))?;
    let name = Path::new(path).file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let short: String = hash.chars().take(8).collect();
    let out = dir.join(format!("{short}-{name}"));
    std::fs::write(&out, &bytes).map_err(|e| format!("无法写入临时文件：{e}"))?;
    Ok(out)
}

#[tauri::command]
pub fn show_file_at_commit(hash: String, path: String, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    let out = file_at_commit_to_temp(&repo, &hash, &path)?;
    Ok(out.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn stage_files(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    let mut args = vec!["add", "--"];
    for p in &paths { args.push(p); }
    run_git(Some(&repo), &args)?;
    Ok(())
}

fn unstage_in(repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    // 尚无提交的分支没有 HEAD，git restore --staged 会报 could not resolve HEAD
    let has_head = run_git(Some(repo), &["rev-parse", "--verify", "HEAD"]).is_ok();
    if has_head {
        let mut args = vec!["restore", "--staged", "--"];
        for p in paths { args.push(p.as_str()); }
        run_git(Some(repo), &args)?;
    } else {
        let mut args = vec!["rm", "--cached", "-f", "--"];
        for p in paths { args.push(p.as_str()); }
        run_git(Some(repo), &args)?;
    }
    Ok(())
}

#[tauri::command]
pub fn unstage_files(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    unstage_in(&repo, &paths)
}

fn discard_file_in(repo: &Path, path: &str, staged: bool) -> Result<(), String> {
    let mut args = vec!["restore"];
    if staged {
        let has_head = run_git(Some(repo), &["rev-parse", "--verify", "HEAD"]).is_ok();
        if !has_head { return Err("当前仓库还没有提交，无法放弃此文件".to_string()); }
        args.extend(["--source=HEAD", "--staged", "--worktree", "--", path]);
    } else {
        args.extend(["--worktree", "--", path]);
    }
    run_git(Some(repo), &args)?;
    Ok(())
}

#[tauri::command]
pub fn discard_file(path: String, staged: bool, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    discard_file_in(&repo, &path, staged)
}

fn split_diff_hunks(diff: &str) -> (String, Vec<String>) {
    let mut header = String::new();
    let mut hunks: Vec<String> = Vec::new();
    let mut in_hunk = false;
    for line in diff.split_inclusive('\n') {
        if line.starts_with("@@") {
            in_hunk = true;
            hunks.push(line.to_string());
        } else if in_hunk {
            if let Some(last) = hunks.last_mut() { last.push_str(line); }
        } else {
            header.push_str(line);
        }
    }
    (header, hunks)
}

fn hunk_patch(diff: &str, header_line: &str, missing: &str) -> Result<String, String> {
    let (file_header, hunks) = split_diff_hunks(diff);
    let want = header_line.trim_end_matches(['\r', '\n']);
    let hunk = hunks
        .iter()
        .find(|h| h.lines().next().map(|l| l.trim_end_matches('\r')) == Some(want))
        .ok_or_else(|| missing.to_string())?;
    let mut patch = file_header.trim_start_matches('\n').to_string();
    patch.push_str(hunk);
    if !patch.ends_with('\n') { patch.push('\n'); }
    Ok(patch)
}

fn stage_hunk_in(repo: &Path, path: &str, header_line: &str, context: Option<u32>) -> Result<(), String> {
    let flag = ctx_flag(context);
    let diff = run_git(Some(repo), &["diff", "--no-color", flag.as_str(), "--", path])?;
    let patch = hunk_patch(&diff, header_line, "找不到要暂存的区块，请刷新差异后重试")?;
    run_git_stdin(repo, &["apply", "--cached", "--recount", "--whitespace=nowarn"], patch.as_bytes())
        .map_err(|e| format!("无法暂存区块：{e}"))?;
    Ok(())
}

#[tauri::command]
pub fn stage_hunk(path: String, header: String, context: Option<u32>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    stage_hunk_in(&repo, &path, &header, context)
}

fn unstage_hunk_in(repo: &Path, path: &str, header_line: &str, context: Option<u32>) -> Result<(), String> {
    let flag = ctx_flag(context);
    let diff = run_git(Some(repo), &["diff", "--no-color", flag.as_str(), "--cached", "--", path])?;
    let patch = hunk_patch(&diff, header_line, "找不到要取消暂存的区块，请刷新差异后重试")?;
    run_git_stdin(repo, &["apply", "-R", "--cached", "--recount", "--whitespace=nowarn"], patch.as_bytes())
        .map_err(|e| format!("无法取消暂存区块：{e}"))?;
    Ok(())
}

#[tauri::command]
pub fn unstage_hunk(path: String, header: String, context: Option<u32>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    unstage_hunk_in(&repo, &path, &header, context)
}

fn discard_hunk_in(repo: &Path, path: &str, header_line: &str, staged: bool, context: Option<u32>) -> Result<(), String> {
    let flag = ctx_flag(context);
    let mut diff_args = vec!["diff", "--no-color", flag.as_str()];
    if staged { diff_args.push("--cached"); }
    diff_args.extend(["--", path]);
    let diff = run_git(Some(repo), &diff_args)?;
    let patch = hunk_patch(&diff, header_line, "找不到要放弃的区块，请刷新差异后重试")?;
    if !staged {
        run_git_stdin(repo, &["apply", "-R", "--recount", "--whitespace=nowarn"], patch.as_bytes())
            .map_err(|e| format!("无法放弃区块：{e}"))?;
        return Ok(());
    }
    // 已暂存的区块：工作区与暂存区一起撤回；工作区有额外改动时不动索引
    run_git_stdin(repo, &["apply", "-R", "--recount", "--whitespace=nowarn"], patch.as_bytes())
        .map_err(|e| format!("工作区该区块有额外改动，无法同时放弃：{e}"))?;
    if let Err(e) = run_git_stdin(repo, &["apply", "-R", "--cached", "--recount", "--whitespace=nowarn"], patch.as_bytes()) {
        let _ = run_git_stdin(repo, &["apply", "--recount", "--whitespace=nowarn"], patch.as_bytes());
        return Err(format!("无法放弃区块：{e}"));
    }
    Ok(())
}

#[tauri::command]
pub fn discard_hunk(path: String, header: String, staged: bool, context: Option<u32>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    discard_hunk_in(&repo, &path, &header, staged, context)
}

fn commit_patch(repo: &Path, hash: &str, path: &str, context: Option<u32>) -> Result<String, String> {
    let flag = ctx_flag(context);
    let raw = match first_parent(repo, hash)? {
        Some(p) => run_git(Some(repo), &["diff", "--no-color", flag.as_str(), &p, hash, "--", path])?,
        None => run_git(Some(repo), &["show", "--format=", "--no-color", flag.as_str(), hash, "--", path])?,
    };
    Ok(raw.trim_start_matches('\n').to_string())
}

fn rollback_commit_file_in(repo: &Path, hash: &str, path: &str) -> Result<(), String> {
    let patch = commit_patch(repo, hash, path, None)?;
    if patch.trim().is_empty() { return Err("该提交中此文件没有差异".to_string()); }
    run_git_stdin(repo, &["apply", "-R", "--recount", "--whitespace=nowarn"], patch.as_bytes())
        .map_err(|e| format!("工作区文件与这次提交不一致（可能已被改动过），无法回滚：{e}"))?;
    Ok(())
}

#[tauri::command]
pub fn rollback_commit_file(hash: String, path: String, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    rollback_commit_file_in(&repo, &hash, &path)
}

fn rollback_commit_hunk_in(repo: &Path, hash: &str, path: &str, header_line: &str, context: Option<u32>) -> Result<(), String> {
    let diff = commit_patch(repo, hash, path, context)?;
    let patch = hunk_patch(&diff, header_line, "找不到要回滚的区块，请刷新差异后重试")?;
    run_git_stdin(repo, &["apply", "-R", "--recount", "--whitespace=nowarn"], patch.as_bytes())
        .map_err(|e| format!("无法回滚区块：{e}"))?;
    Ok(())
}

#[tauri::command]
pub fn rollback_commit_hunk(hash: String, path: String, header: String, context: Option<u32>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    rollback_commit_hunk_in(&repo, &hash, &path, &header, context)
}

fn safe_rel_path(path: &str) -> Result<&str, String> {
    if path.is_empty() || path.contains('\0') {
        return Err(format!("文件路径不合法：{path}"));
    }
    let p = Path::new(path);
    if p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_))) {
        return Err(format!("文件路径不合法：{path}"));
    }
    Ok(path)
}

fn read_rev_blob(repo: &Path, spec: &str) -> Vec<u8> {
    run_git_bytes(repo, &["show", spec]).unwrap_or_default()
}

/// 取两版内容用于外部对比：commit 模式取父提交与提交版本；stash 取贮藏前后（未跟踪文件左侧为空）；工作区取暂存区与磁盘（已暂存取 HEAD 与暂存区）
fn compare_versions(repo: &Path, mode: &str, hash: Option<&str>, reflog: Option<&str>, rel: &str, staged: bool) -> Result<(Vec<u8>, Vec<u8>), String> {
    match mode {
        "commit" => {
            let hash = hash.ok_or_else(|| "缺少提交号".to_string())?;
            let old = match first_parent(repo, hash)? {
                Some(p) => read_rev_blob(repo, &format!("{p}:{rel}")),
                None => Vec::new(),
            };
            let new = read_rev_blob(repo, &format!("{hash}:{rel}"));
            Ok((old, new))
        }
        "stash" => {
            let reflog = reflog.ok_or_else(|| "缺少贮藏标识".to_string())?;
            let base = format!("{reflog}^1");
            let diff = run_git(Some(repo), &["diff", "--no-color", &base, reflog, "--", rel])?;
            if !diff.trim().is_empty() {
                Ok((read_rev_blob(repo, &format!("{base}:{rel}")), read_rev_blob(repo, &format!("{reflog}:{rel}"))))
            } else {
                let third = format!("{reflog}^3");
                Ok((Vec::new(), read_rev_blob(repo, &format!("{third}:{rel}"))))
            }
        }
        _ => {
            if staged {
                Ok((read_rev_blob(repo, &format!("HEAD:{rel}")), read_rev_blob(repo, &format!(":{rel}"))))
            } else {
                Ok((read_rev_blob(repo, &format!(":{rel}")), std::fs::read(repo.join(rel)).unwrap_or_default()))
            }
        }
    }
}

fn prune_compare_dirs(root: &Path, max_age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(root) else { return; };
    let now = std::time::SystemTime::now();
    for ent in entries.flatten() {
        let p = ent.path();
        if !p.is_dir() { continue; }
        let expired = ent.metadata().and_then(|m| m.modified()).map(|t| now.duration_since(t).unwrap_or_default() > max_age).unwrap_or(false);
        if expired { let _ = std::fs::remove_dir_all(&p); }
    }
}

#[cfg(target_os = "macos")]
fn launch_compare_tool(target: &str, old: &Path, new: &Path) -> Result<(), String> {
    if target == "bcompare" {
        let bin = Path::new("/Applications/Beyond Compare.app/Contents/MacOS/bcompare");
        if bin.exists() {
            return Command::new(bin).arg(old).arg(new).stdout(Stdio::null()).stderr(Stdio::null())
                .spawn().map(|_| ()).map_err(|_| "无法启动 Beyond Compare，请确认已安装 Beyond Compare".to_string());
        }
        let out = Command::new("open").args(["-a", "Beyond Compare"]).arg(old).arg(new).output();
        return match out {
            Ok(o) if o.status.success() => Ok(()),
            _ => Err("无法启动 Beyond Compare，请确认已安装 Beyond Compare".to_string()),
        };
    }
    let cli = Path::new("/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code");
    if cli.exists()
        && Command::new(cli).arg("--diff").arg(old).arg(new).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
    {
        return Ok(());
    }
    let out = Command::new("open").args(["-a", "Visual Studio Code", "--args", "--diff"]).arg(old).arg(new).output();
    match out {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err("无法启动 VS Code，请确认已安装 Visual Studio Code".to_string()),
    }
}

#[cfg(target_os = "windows")]
fn launch_compare_tool(target: &str, old: &Path, new: &Path) -> Result<(), String> {
    if target == "bcompare" {
        let mut cands: Vec<PathBuf> = Vec::new();
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Ok(base) = std::env::var(var) {
                for ver in ["Beyond Compare 5", "Beyond Compare 4"] {
                    cands.push(PathBuf::from(&base).join(ver).join("BCompare.exe"));
                }
            }
        }
        if let Some(exe) = cands.into_iter().find(|p| p.exists()) {
            return Command::new(exe).arg(old).arg(new).spawn().map(|_| ()).map_err(|e| format!("无法启动 Beyond Compare：{e}"));
        }
        let out = Command::new("cmd").args(["/C", "BCompare.exe"]).arg(old).arg(new).output();
        return match out {
            Ok(o) if o.status.success() => Ok(()),
            _ => Err("无法启动 Beyond Compare，请确认已安装 Beyond Compare 4/5".to_string()),
        };
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        cands.push(PathBuf::from(local).join("Programs").join("Microsoft VS Code").join("Code.exe"));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(var) {
            cands.push(PathBuf::from(base).join("Microsoft VS Code").join("Code.exe"));
        }
    }
    if let Some(exe) = cands.into_iter().find(|p| p.exists()) {
        return Command::new(exe).arg("--diff").arg(old).arg(new).spawn().map(|_| ()).map_err(|e| format!("无法启动 VS Code：{e}"));
    }
    let out = Command::new("cmd").args(["/C", "code", "--diff"]).arg(old).arg(new).output();
    match out {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err("无法启动 VS Code，请确认已安装 Visual Studio Code".to_string()),
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch_compare_tool(target: &str, old: &Path, new: &Path) -> Result<(), String> {
    let mut c = if target == "bcompare" {
        let mut c = Command::new("bcompare");
        c.arg(old).arg(new);
        c
    } else {
        let mut c = Command::new("code");
        c.arg("--diff").arg(old).arg(new);
        c
    };
    c.stdout(Stdio::null()).stderr(Stdio::null());
    c.spawn().map(|_| ()).map_err(|_| if target == "bcompare" {
        "无法启动 Beyond Compare，请确认已安装".to_string()
    } else {
        "无法启动 VS Code，请确认已安装 Visual Studio Code".to_string()
    })
}

#[tauri::command]
pub fn compare_file(target: String, mode: String, hash: Option<String>, reflog: Option<String>, path: String, staged: bool, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    let rel = safe_rel_path(&path)?;
    let (old, new) = compare_versions(&repo, &mode, hash.as_deref(), reflog.as_deref(), rel, staged)?;
    let root = std::env::temp_dir().join("GitDesk-compare");
    prune_compare_dirs(&root, std::time::Duration::from_secs(24 * 60 * 60));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = root.join(format!("{stamp}-{}", std::process::id()));
    let old_path = dir.join("old").join(rel);
    let new_path = dir.join("new").join(rel);
    for (p, bytes) in [(&old_path, &old), (&new_path, &new)] {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("无法创建临时对比目录：{e}"))?;
        }
        std::fs::write(p, bytes).map_err(|e| format!("无法写入临时对比文件：{e}"))?;
    }
    launch_compare_tool(&target, &old_path, &new_path)
}

fn escape_ignore_pattern(path: &str) -> String {
    let mut out = String::new();
    for ch in path.chars() {
        if matches!(ch, '*' | '?' | '[' | ']' | '\\') { out.push('\\'); }
        out.push(ch);
    }
    if out.ends_with(' ') {
        out.pop();
        out.push_str("\\ ");
    }
    out
}

fn ignore_in(repo: &Path, paths: &[String]) -> Result<usize, String> {
    if paths.is_empty() { return Ok(0); }
    let file = repo.join(".gitignore");
    let mut content = std::fs::read_to_string(&file).unwrap_or_default();
    let mut seen: std::collections::HashSet<String> = content.lines().map(|l| l.trim().to_string()).collect();
    let mut added = 0;
    for path in paths {
        let norm = path.replace('\\', "/");
        let norm = norm.trim_start_matches("./").trim_start_matches('/');
        if norm.is_empty() { continue; }
        let pattern = format!("/{}", escape_ignore_pattern(norm));
        if seen.contains(&pattern) { continue; }
        if !content.is_empty() && !content.ends_with('\n') { content.push('\n'); }
        content.push_str(&pattern);
        content.push('\n');
        seen.insert(pattern);
        added += 1;
    }
    if added > 0 {
        std::fs::write(&file, content).map_err(|e| format!("无法写入 .gitignore：{e}"))?;
    }
    Ok(added)
}

#[tauri::command]
pub fn ignore_paths(paths: Vec<String>, state: tauri::State<AppState>) -> Result<usize, String> {
    let repo = repo_path(&state)?;
    ignore_in(&repo, &paths)
}

fn stop_tracking_in(repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    let mut args = vec!["rm", "--cached", "-f", "--"];
    for p in paths { args.push(p.as_str()); }
    run_git(Some(repo), &args)?;
    Ok(())
}

#[tauri::command]
pub fn stop_tracking(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    stop_tracking_in(&repo, &paths)
}

fn remove_in(repo: &Path, paths: &[String]) -> Result<(), String> {
    let mut tracked = Vec::new();
    let mut untracked = Vec::new();
    for p in paths {
        if run_git(Some(repo), &["ls-files", "--error-unmatch", "--", p]).is_ok() {
            tracked.push(p.as_str());
        } else {
            untracked.push(p.as_str());
        }
    }
    if !tracked.is_empty() {
        let mut args = vec!["rm", "-f", "--"];
        args.extend(tracked);
        run_git(Some(repo), &args)?;
    }
    for p in untracked {
        let full = repo.join(p);
        if full.is_file() || full.is_symlink() {
            std::fs::remove_file(&full).map_err(|e| format!("无法删除 {p}：{e}"))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn remove_paths(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    remove_in(&repo, &paths)
}

fn reset_in(repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    let mut args = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
    for p in paths { args.push(p.as_str()); }
    run_git(Some(repo), &args)?;
    Ok(())
}

#[tauri::command]
pub fn reset_paths(paths: Vec<String>, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    reset_in(&repo, &paths)
}

#[tauri::command]
pub fn commit(message: String, amend: bool, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    if message.trim().is_empty() { return Err("提交信息不能为空".to_string()); }
    if amend {
        let has_head = run_git(Some(&repo), &["rev-parse", "--verify", "HEAD"]).is_ok();
        if !has_head { return Err("当前仓库还没有提交，无法更改上一次提交".to_string()); }
    }
    let mut args = vec!["commit", "-m", &message];
    if amend { args.push("--amend"); }
    run_git(Some(&repo), &args)?;
    let hash = run_git(Some(&repo), &["rev-parse", "--short", "HEAD"])?;
    Ok(hash.trim().to_string())
}

#[tauri::command]
pub fn head_message(state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    let out = run_git(Some(&repo), &["log", "-1", "--pretty=format:%B"])
        .map_err(|_| "当前仓库还没有提交，无法更改上一次提交".to_string())?;
    Ok(out.trim_end().to_string())
}

fn reset_last_commit(repo: &Path) -> Result<String, String> {
    let head = run_git(Some(repo), &["rev-parse", "--short", "HEAD"])
        .map_err(|_| "没有可撤销的上一次提交".to_string())?;
    let parents = run_git(Some(repo), &["rev-list", "--parents", "-n", "1", "HEAD"])?;
    if parents.split_whitespace().count() < 2 {
        return Err("没有可撤销的上一次提交".to_string());
    }
    run_git(Some(repo), &["reset", "--soft", "HEAD~1"])?;
    Ok(head.trim().to_string())
}

#[tauri::command]
pub fn undo_last_commit(state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    reset_last_commit(&repo)
}

fn brief_err(s: &str) -> String {
    let lines: Vec<&str> = s
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.to_lowercase().starts_with("hint:"))
        .take(2)
        .collect();
    if lines.is_empty() { "git 操作失败".to_string() } else { lines.join("；") }
}

fn validate_branch_name(repo: &Path, name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() { return Err("分支名不能为空".to_string()); }
    if n.starts_with('-') { return Err(format!("分支名「{n}」不合法")); }
    let full = format!("refs/heads/{n}");
    run_git(Some(repo), &["check-ref-format", &full])
        .map(|_| n.to_string())
        .map_err(|_| format!("分支名「{n}」不合法"))
}

fn validate_tag_name(repo: &Path, name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() { return Err("标签名不能为空".to_string()); }
    if n.starts_with('-') { return Err(format!("标签名「{n}」不合法")); }
    let full = format!("refs/tags/{n}");
    run_git(Some(repo), &["check-ref-format", &full])
        .map(|_| n.to_string())
        .map_err(|_| format!("标签名「{n}」不合法"))
}

fn create_branch_in(repo: &Path, name: &str, at: &str) -> Result<(), String> {
    let n = validate_branch_name(repo, name)?;
    run_git(Some(repo), &["branch", &n, at]).map_err(|e| {
        if e.to_lowercase().contains("already exists") {
            format!("分支「{n}」已存在")
        } else {
            format!("无法创建分支：{}", brief_err(&e))
        }
    })?;
    Ok(())
}

#[tauri::command]
pub fn create_branch(name: String, at: String, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    create_branch_in(&repo, &name, &at)
}

/// 「删除分支」对话框勾选的引用：短名 + 本地/远端
#[derive(Deserialize)]
pub struct BranchRef {
    pub name: String,
    pub kind: String,
}

/// 本地用 `branch -d/-D`，远端用 `push <remote> --delete <branch>`；
/// force 只作用于本地（对应 SourceTree 的「忽略合并状态强行删除」）。
/// 逐项执行并汇总，部分失败时也如实报告已删除的分支，方便前端刷新后仍能看到真实状态。
fn delete_branches_in(repo: &Path, refs: &[BranchRef], force: bool) -> Result<String, NetFailure> {
    if refs.is_empty() {
        return Err(NetFailure::new("other", "请先选择要删除的分支", ""));
    }
    let current = current_branch_name(repo);
    let mut done: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for r in refs {
        let name = r.name.trim();
        if name.is_empty() || name.starts_with('-') || name.contains("..") || name.contains(' ') {
            errors.push(format!("分支名「{}」不合法", r.name));
            continue;
        }
        match r.kind.as_str() {
            "local" => {
                if name == current {
                    errors.push(format!("不能删除当前所在分支「{name}」，请先切换到其它分支"));
                    continue;
                }
                if run_git(Some(repo), &["show-ref", "--verify", "--quiet", &format!("refs/heads/{name}")]).is_err() {
                    errors.push(format!("本地分支「{name}」不存在"));
                    continue;
                }
                let flag = if force { "-D" } else { "-d" };
                match run_git(Some(repo), &["branch", flag, name]) {
                    Ok(_) => done.push(name.to_string()),
                    Err(e) => {
                        let low = e.to_lowercase();
                        if !force && (low.contains("not fully merged") || low.contains("is not fully merged")) {
                            errors.push(format!("分支「{name}」尚未完全合并：勾选「忽略合并状态强行删除」可强制删除"));
                        } else {
                            errors.push(format!("删除本地分支「{name}」失败：{}", brief_err(&e)));
                        }
                    }
                }
            }
            "remote" => {
                let Some((remote, branch)) = name.split_once('/') else {
                    errors.push(format!("远端分支「{name}」格式不正确"));
                    continue;
                };
                if remote.is_empty() || branch.is_empty() || remote.starts_with('-') {
                    errors.push(format!("远端分支「{name}」格式不正确"));
                    continue;
                }
                if run_git(Some(repo), &["show-ref", "--verify", "--quiet", &format!("refs/remotes/{name}")]).is_err() {
                    errors.push(format!("远端分支「{name}」不存在"));
                    continue;
                }
                let args = vec!["push", remote, "--delete", branch];
                match run_git_net_raw(Some(repo), &args, NET_TIMEOUT_SECS) {
                    Ok(_) => {
                        // push --delete 多数情况会清理远端跟踪引用，这里兜底保证侧栏立即消失
                        let _ = run_git(Some(repo), &["update-ref", "-d", &format!("refs/remotes/{name}")]);
                        done.push(name.to_string());
                    }
                    Err(f) if f.code == "auth" => {
                        let prefix = if done.is_empty() { String::new() } else { format!("已删除：{}\n", done.join("、")) };
                        return Err(NetFailure::new("auth", format!("{prefix}{}", f.message), f.detail));
                    }
                    Err(f) => errors.push(format!("删除远端分支「{name}」失败：{}", f.message)),
                }
            }
            _ => errors.push(format!("未知的分支类型：{}", r.kind)),
        }
    }

    if errors.is_empty() {
        Ok(format!("已删除 {} 个分支：{}", done.len(), done.join("、")))
    } else {
        let mut lines = Vec::new();
        if !done.is_empty() { lines.push(format!("已删除：{}", done.join("、"))); }
        lines.extend(errors);
        Err(NetFailure::new("other", lines.join("\n"), ""))
    }
}

#[tauri::command]
pub async fn delete_branches(
    refs: Vec<BranchRef>,
    force: Option<bool>,
    state: tauri::State<'_, AppState>,
) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    let force = force.unwrap_or(false);
    let outcome = tauri::async_runtime::spawn_blocking(move || delete_branches_in(&repo, &refs, force))
        .await
        .map_err(|e| format!("任务执行失败：{e}"))?;
    Ok(sync_outcome(outcome))
}

fn create_tag_in(repo: &Path, name: &str, hash: &str, message: &str) -> Result<(), String> {
    let n = validate_tag_name(repo, name)?;
    let m = message.trim();
    let res = if m.is_empty() {
        run_git(Some(repo), &["tag", &n, hash])
    } else {
        run_git(Some(repo), &["tag", "-a", &n, "-m", m, hash])
    };
    res.map_err(|e| {
        if e.to_lowercase().contains("already exists") {
            format!("标签「{n}」已存在")
        } else {
            format!("无法创建标签：{}", brief_err(&e))
        }
    })?;
    Ok(())
}

#[tauri::command]
pub fn create_tag(name: String, hash: String, message: String, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    create_tag_in(&repo, &name, &hash, &message)
}

fn create_patch_in(repo: &Path, hash: &str, dir: &str) -> Result<String, String> {
    let out = run_git(Some(repo), &["format-patch", "-1", "--output-directory", dir, hash])
        .map_err(|e| format!("无法创建补丁：{}", brief_err(&e)))?;
    let path = out.lines().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("");
    if path.is_empty() {
        return Err("该提交无法生成补丁（可能是合并提交）".to_string());
    }
    Ok(path.to_string())
}

#[tauri::command]
pub fn create_patch(hash: String, dir: String, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    create_patch_in(&repo, &hash, &dir)
}

fn reset_to_commit_in(repo: &Path, hash: &str, mode: &str) -> Result<(), String> {
    let flag = match mode {
        "soft" => "--soft",
        "mixed" => "--mixed",
        "hard" => "--hard",
        _ => return Err("不支持的重置方式".to_string()),
    };
    run_git(Some(repo), &["reset", flag, hash]).map_err(|e| format!("重置失败：{}", brief_err(&e)))?;
    Ok(())
}

#[tauri::command]
pub fn reset_to_commit(hash: String, mode: String, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    reset_to_commit_in(&repo, &hash, &mode)
}

fn revert_commit_in(repo: &Path, hash: &str) -> Result<String, String> {
    match run_git(Some(repo), &["revert", "--no-edit", hash]) {
        Ok(_) => {
            let h = run_git(Some(repo), &["rev-parse", "--short", "HEAD"])?;
            Ok(h.trim().to_string())
        }
        Err(e) => {
            let _ = run_git(Some(repo), &["revert", "--abort"]);
            let low = e.to_lowercase();
            if low.contains("is a merge") {
                Err("该提交是合并提交，暂不支持直接回滚".to_string())
            } else if low.contains("local changes") || low.contains("would be overwritten") {
                Err(format!("工作区有未提交改动，无法回滚：{}", brief_err(&e)))
            } else {
                Err(format!("回滚失败，已中止：{}", brief_err(&e)))
            }
        }
    }
}

#[tauri::command]
pub fn revert_commit(hash: String, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    revert_commit_in(&repo, &hash)
}

fn cherry_pick_in(repo: &Path, hash: &str) -> Result<String, String> {
    match run_git(Some(repo), &["cherry-pick", hash]) {
        Ok(_) => {
            let h = run_git(Some(repo), &["rev-parse", "--short", "HEAD"])?;
            Ok(h.trim().to_string())
        }
        Err(e) => {
            let _ = run_git(Some(repo), &["cherry-pick", "--abort"]);
            let low = e.to_lowercase();
            if low.contains("is a merge") {
                Err("该提交是合并提交，暂不支持直接遴选".to_string())
            } else if low.contains("empty") {
                Err("该提交的改动已在当前分支中，遴选后没有变化，已中止".to_string())
            } else if low.contains("local changes") || low.contains("would be overwritten") {
                Err(format!("工作区有未提交改动，无法遴选：{}", brief_err(&e)))
            } else {
                Err(format!("遴选失败，已中止：{}", brief_err(&e)))
            }
        }
    }
}

#[tauri::command]
pub fn cherry_pick_commit(hash: String, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    cherry_pick_in(&repo, &hash)
}

fn checkout_commit_in(repo: &Path, hash: &str) -> Result<String, String> {
    run_git(Some(repo), &["checkout", hash]).map_err(|e| {
        let low = e.to_lowercase();
        if low.contains("local changes") || low.contains("would be overwritten") {
            format!("工作区有未提交改动，无法检出：{}", brief_err(&e))
        } else {
            format!("检出失败：{}", brief_err(&e))
        }
    })?;
    let short = run_git(Some(repo), &["rev-parse", "--short", "HEAD"])?;
    Ok(short.trim().to_string())
}

#[tauri::command]
pub fn checkout_commit(hash: String, state: tauri::State<AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    checkout_commit_in(&repo, &hash)
}

fn checkout_branch_in(repo: &Path, name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("分支名不能为空".to_string());
    }
    if run_git(Some(repo), &["check-ref-format", &format!("refs/heads/{n}")]).is_err() {
        return Err(format!("分支名「{n}」不合法"));
    }
    if run_git(Some(repo), &["show-ref", "--verify", "--quiet", &format!("refs/heads/{n}")]).is_err() {
        return Err(format!("分支「{n}」不存在"));
    }
    run_git(Some(repo), &["checkout", n]).map_err(|e| {
        let low = e.to_lowercase();
        if low.contains("local changes") || low.contains("would be overwritten") {
            format!("工作区有未提交改动，无法切换分支：{}", brief_err(&e))
        } else {
            format!("切换分支失败：{}", brief_err(&e))
        }
    })?;
    Ok(())
}

#[tauri::command]
pub fn checkout_branch(name: String, state: tauri::State<AppState>) -> Result<(), String> {
    let repo = repo_path(&state)?;
    checkout_branch_in(&repo, &name)
}

#[derive(Serialize)]
pub struct BranchInfo {
    pub name: String,
    pub kind: String,
    pub current: bool,
    /// 分支尖端提交哈希，用于侧边栏单击时在历史列表中定位并选中
    pub hash: String,
}

/// 解析 for-each-ref 输出；refname 全名用于过滤 `refs/remotes/origin/HEAD` 这类符号引用
/// （它的 refname:short 恰好是 "origin"，用短名判断 `ends_with("/HEAD")` 会漏掉）。
fn parse_branch_lines(out: &str, kind: &str, result: &mut Vec<BranchInfo>) {
    for line in out.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 4 { continue; }
        if f[0].ends_with("/HEAD") { continue; }
        result.push(BranchInfo {
            name: f[1].to_string(),
            kind: kind.to_string(),
            current: f[3].trim() == "*",
            hash: f[2].to_string(),
        });
    }
}

fn branches_in(repo: &Path) -> Result<Vec<BranchInfo>, String> {
    let fmt = "%(refname)%09%(refname:short)%09%(objectname)%09%(HEAD)";
    let mut result = Vec::new();
    for (refdir, kind) in [("refs/heads", "local"), ("refs/remotes", "remote")] {
        let out = run_git(Some(repo), &["for-each-ref", refdir, &format!("--format={fmt}")])?;
        parse_branch_lines(&out, kind, &mut result);
    }
    Ok(result)
}

#[tauri::command]
pub async fn branches(state: tauri::State<'_, AppState>) -> Result<Vec<BranchInfo>, String> {
    let repo = repo_path(&state)?;
    tauri::async_runtime::spawn_blocking(move || branches_in(&repo))
        .await
        .map_err(|e| format!("任务执行失败：{e}"))?
}

#[tauri::command]
pub async fn tags(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    let repo = repo_path(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let out = run_git(Some(&repo), &["tag", "--sort=-creatordate"])?;
        Ok(out.lines().map(|s| s.to_string()).filter(|s| !s.is_empty()).collect())
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?
}

#[derive(Serialize, Clone)]
pub struct StashInfo {
    /// stash@{0} 这类引用，供 apply / pop / drop 定位
    pub reflog: String,
    pub message: String,
    /// 贮藏提交的短哈希，用于详情展示
    pub hash: String,
    /// 创建时间（Unix 秒），供前端显示相对时间
    pub time: i64,
}

fn stash_err(stderr: &str) -> String {
    let s = friendly_net_error(stderr);
    if s.to_lowercase().contains("conflict") {
        format!("应用贮藏时发生冲突，请先解决冲突（贮藏记录仍保留）\n{s}")
    } else {
        s
    }
}

fn stash_list_in(repo: &Path) -> Result<Vec<StashInfo>, String> {
    let out = run_git(Some(repo), &["stash", "list", "--pretty=format:%gd%x1f%gs%x1f%h%x1f%ct"])?;
    Ok(out.lines().filter_map(|line| {
        let mut it = line.split('\x1f');
        let reflog = it.next().unwrap_or("").trim().to_string();
        let message = it.next().unwrap_or("").trim().to_string();
        let hash = it.next().unwrap_or("").trim().to_string();
        let time = it.next().unwrap_or("").trim().parse::<i64>().unwrap_or(0);
        if reflog.is_empty() { None } else { Some(StashInfo { reflog, message, hash, time }) }
    }).collect())
}

fn stash_save_in(
    repo: &Path,
    message: Option<&str>,
    keep_index: bool,
    include_untracked: bool,
) -> Result<String, String> {
    let msg = message.map(str::trim).filter(|m| !m.is_empty());
    let mut args: Vec<&str> = vec!["stash", "push"];
    // SourceTree 的「Keep staged changes」「Include untracked files」对应这两个选项
    if keep_index { args.push("--keep-index"); }
    if include_untracked { args.push("--include-untracked"); }
    if let Some(m) = msg { args.push("-m"); args.push(m); }
    let out = run_git(Some(repo), &args).map_err(|e| stash_err(&e))?;
    if out.contains("No local changes to save") {
        return Ok("工作区没有改动，无需贮藏".to_string());
    }
    let mut suffix = Vec::new();
    if keep_index { suffix.push("保留暂存"); }
    if include_untracked { suffix.push("含未跟踪文件"); }
    let opts = if suffix.is_empty() { String::new() } else { format!("（{}）", suffix.join(" · ")) };
    Ok(match msg {
        Some(m) => format!("已贮藏工作区更改：{m}{opts}"),
        None => format!("已贮藏工作区更改{opts}"),
    })
}

/// 解析 `git diff --name-status` / `git diff-tree --name-status` 的输出为文件列表
fn parse_name_status(out: &str, entries: &mut Vec<FileEntry>) {
    for line in out.lines() {
        if line.trim().is_empty() { continue; }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 2 { continue; }
        let x = f[0].chars().next().unwrap_or('M');
        let path = f[f.len() - 1].trim_matches('"').to_string();
        if entries.iter().any(|e| e.path == path) { continue; }
        entries.push(FileEntry { path, x, y: ' ' });
    }
}

/// 选中某个贮藏后在文件状态区展示的文件列表。
/// 已跟踪改动在 `<reflog>^1..<reflog>`，未跟踪文件在第三父提交 `<reflog>^3`。
fn stash_files_in(repo: &Path, reflog: &str) -> Result<Vec<FileEntry>, String> {
    let base = format!("{reflog}^1");
    let tracked = run_git(Some(repo), &["diff", "--name-status", "--no-color", &base, reflog])?;
    let mut entries = Vec::new();
    parse_name_status(&tracked, &mut entries);
    let third = format!("{reflog}^3");
    if let Ok(out) = run_git(Some(repo), &["diff-tree", "--no-commit-id", "--name-status", "-r", "--root", &third]) {
        parse_name_status(&out, &mut entries);
    }
    Ok(entries)
}

/// 选中贮藏中某个文件时的差异；未跟踪文件从第三父提交取补丁
fn stash_diff_in(repo: &Path, reflog: &str, path: &str, context: Option<u32>) -> Result<String, String> {
    let flag = ctx_flag(context);
    let base = format!("{reflog}^1");
    let out = run_git(Some(repo), &["diff", "--no-color", flag.as_str(), &base, reflog, "--", path])?;
    if !out.trim().is_empty() { return Ok(out); }
    let third = format!("{reflog}^3");
    Ok(run_git(Some(repo), &["show", "--format=", "--no-color", flag.as_str(), &third, "--", path]).unwrap_or_default())
}

fn stash_action_in(repo: &Path, action: &str, reflog: &str, reindex: bool) -> Result<String, String> {
    let verb = match action {
        "apply" => "apply",
        "pop" => "pop",
        "drop" => "drop",
        _ => return Err("未知的贮藏操作".to_string()),
    };
    let mut args = vec!["stash", verb];
    // 对应 SourceTree 应用贮藏时的「Reinstate index」
    if reindex && action != "drop" { args.push("--index"); }
    args.push(reflog);
    run_git(Some(repo), &args).map_err(|e| stash_err(&e))?;
    Ok(match action {
        "apply" => format!("已应用贮藏 {reflog}（记录仍保留）"),
        "pop" => format!("已应用并删除贮藏 {reflog}"),
        _ => format!("已删除贮藏 {reflog}"),
    })
}

#[tauri::command]
pub async fn stashes(state: tauri::State<'_, AppState>) -> Result<Vec<StashInfo>, String> {
    let repo = repo_path(&state)?;
    tauri::async_runtime::spawn_blocking(move || stash_list_in(&repo))
        .await
        .map_err(|e| format!("任务执行失败：{e}"))?
}

#[tauri::command]
pub fn stash_files(state: tauri::State<AppState>, reflog: String) -> Result<Vec<FileEntry>, String> {
    stash_files_in(&repo_path(&state)?, &reflog)
}

#[tauri::command]
pub fn stash_diff(state: tauri::State<AppState>, reflog: String, path: String, context: Option<u32>) -> Result<String, String> {
    stash_diff_in(&repo_path(&state)?, &reflog, &path, context)
}

#[tauri::command]
pub fn stash_save(
    state: tauri::State<AppState>,
    message: Option<String>,
    keep_index: Option<bool>,
    include_untracked: Option<bool>,
) -> Result<String, String> {
    stash_save_in(
        &repo_path(&state)?,
        message.as_deref(),
        keep_index.unwrap_or(false),
        include_untracked.unwrap_or(false),
    )
}

#[tauri::command]
pub fn stash_apply(state: tauri::State<AppState>, reflog: String, reindex: Option<bool>) -> Result<String, String> {
    stash_action_in(&repo_path(&state)?, "apply", &reflog, reindex.unwrap_or(false))
}

#[tauri::command]
pub fn stash_pop(state: tauri::State<AppState>, reflog: String, reindex: Option<bool>) -> Result<String, String> {
    stash_action_in(&repo_path(&state)?, "pop", &reflog, reindex.unwrap_or(false))
}

#[tauri::command]
pub fn stash_drop(state: tauri::State<AppState>, reflog: String) -> Result<String, String> {
    stash_action_in(&repo_path(&state)?, "drop", &reflog, false)
}

#[tauri::command]
pub async fn fetch(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let repo = repo_path(&state)?;
    run_git_net_async(Some(repo), vec!["fetch".into(), "--all".into(), "--prune".into()], NET_TIMEOUT_SECS).await
}

#[tauri::command]
pub async fn fetch_repo(path: String) -> Result<String, String> {
    let repo = PathBuf::from(&path);
    if !repo.is_dir() { return Err("不是文件夹".to_string()); }
    run_git_net_async(Some(repo), vec!["fetch".into(), "--all".into(), "--prune".into()], NET_TIMEOUT_SECS).await
}

fn git_absolute_dir(repo: &Path) -> Option<PathBuf> {
    let out = run_git(Some(repo), &["rev-parse", "--absolute-git-dir"]).ok()?;
    let s = out.trim();
    if s.is_empty() { None } else { Some(PathBuf::from(s)) }
}

fn git_state_exists(repo: &Path, name: &str) -> bool {
    git_absolute_dir(repo).map(|d| d.join(name).exists()).unwrap_or(false)
}

fn is_rebasing(repo: &Path) -> bool {
    git_state_exists(repo, "rebase-merge") || git_state_exists(repo, "rebase-apply")
}

fn is_merging(repo: &Path) -> bool {
    git_state_exists(repo, "MERGE_HEAD")
}

fn current_branch_name(repo: &Path) -> String {
    if is_detached(repo) { return "分离 HEAD".to_string(); }
    run_git(Some(repo), &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

// (本地分支, 上游跟踪分支)；分离 HEAD 时取指向同一提交且配置了上游的本地分支
fn upstream_info(repo: &Path) -> Option<(String, String)> {
    if is_detached(repo) {
        return detached_tracking_branch(repo);
    }
    let branch = current_branch_name(repo);
    if branch.is_empty() || branch == "分离 HEAD" { return None; }
    let up = run_git(Some(repo), &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
        .ok()?
        .trim()
        .to_string();
    if up.is_empty() { None } else { Some((branch, up)) }
}

fn pull_local_strategy(repo: &Path, strategy: &str, reattach: bool) -> Result<String, NetFailure> {
    if is_detached(repo) {
        if !reattach {
            return Err(NetFailure::new("detached", "当前处于分离 HEAD，请先切换到本地分支后再拉取", ""));
        }
        let Some((branch, _)) = detached_tracking_branch(repo) else {
            return Err(NetFailure::new(
                "detached",
                "当前处于分离 HEAD，且当前提交不属于任何本地分支，请先手动切换到分支后再拉取",
                "",
            ));
        };
        // HEAD 与该分支指向同一提交，切回分支不改动工作区文件
        run_git_action(repo, &["checkout", &branch])
            .map_err(|e| NetFailure::new(&e.code, format!("切回分支 {branch} 失败：{}", e.message), e.detail))?;
    }
    let (args, ok_msg): (Vec<&str>, &str) = match strategy.to_ascii_lowercase().as_str() {
        // 不允许 Git 静默 stash 未提交改动，也不读取用户的全局 pull 策略
        "rebase" => (vec!["-c", "rebase.autoStash=false", "pull", "--rebase"], "变基同步完成"),
        "merge" => (vec!["-c", "pull.rebase=false", "pull", "--no-rebase", "--no-edit"], "合并同步完成"),
        "ff" | "auto" | "" => (vec!["-c", "pull.ff=only", "pull", "--ff-only", "--no-rebase"], "拉取完成"),
        other => return Err(NetFailure::new("other", format!("不支持的同步方式：{other}"), "")),
    };
    run_git_net_raw(Some(repo), &args, NET_TIMEOUT_SECS).map(|_| ok_msg.to_string())
}

#[tauri::command]
pub async fn pull(strategy: Option<String>, state: tauri::State<'_, AppState>) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    let strategy = strategy.unwrap_or_else(|| "ff".to_string());
    let outcome = tauri::async_runtime::spawn_blocking(move || pull_local_strategy(&repo, &strategy, true))
        .await
        .map_err(|e| format!("任务执行失败：{e}"))?;
    Ok(sync_outcome(outcome))
}

#[tauri::command]
pub async fn push(force: Option<bool>, state: tauri::State<'_, AppState>) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    let force = force.unwrap_or(false);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let args: Vec<&str> = if force {
            vec!["push", "--force-with-lease"]
        } else {
            vec!["push"]
        };
        run_git_net_raw(Some(&repo), &args, NET_TIMEOUT_SECS).map(|_| "推送完成".to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?;
    Ok(sync_outcome(outcome))
}

#[derive(Serialize)]
pub struct SyncCommit {
    pub hash: String,
    pub short: String,
    pub subject: String,
    pub author: String,
    pub date: String,
}

#[derive(Serialize)]
pub struct DivergenceInfo {
    pub branch: String,
    pub upstream: String,
    pub ahead: u32,
    pub behind: u32,
    pub local: Vec<SyncCommit>,
    pub remote: Vec<SyncCommit>,
    pub dirty: bool,
    pub detached: bool,
    pub has_upstream: bool,
    pub rebasing: bool,
    pub merging: bool,
}

fn read_sync_commits(repo: &Path, range: &str) -> Vec<SyncCommit> {
    let fmt = "--format=%H%x1f%h%x1f%an%x1f%at%x1f%s";
    let Ok(out) = run_git(Some(repo), &["log", "-n", "30", fmt, range]) else {
        return Vec::new();
    };
    out.lines()
        .filter_map(|line| {
            let mut it = line.splitn(5, '\x1f');
            let hash = it.next()?.to_string();
            let short = it.next()?.to_string();
            let author = it.next()?.to_string();
            let date = it.next()?.to_string();
            let subject = it.next().unwrap_or("").to_string();
            if hash.is_empty() { None } else { Some(SyncCommit { hash, short, subject, author, date }) }
        })
        .collect()
}

fn divergence_info_in(repo: &Path) -> DivergenceInfo {
    let detached = is_detached(repo);
    let (branch, upstream, has_upstream) = match upstream_info(repo) {
        Some((b, u)) => (b, u, true),
        None => (current_branch_name(repo), String::new(), false),
    };
    let mut ahead = 0u32;
    let mut behind = 0u32;
    let mut local = Vec::new();
    let mut remote = Vec::new();
    if has_upstream {
        if let Ok(s) = run_git(Some(repo), &["rev-list", "--left-right", "--count", &format!("{upstream}...HEAD")]) {
            let mut it = s.split_whitespace();
            behind = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            ahead = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        }
        local = read_sync_commits(repo, &format!("{upstream}..HEAD"));
        remote = read_sync_commits(repo, &format!("HEAD..{upstream}"));
    }
    let dirty = run_git(Some(repo), &["status", "--porcelain", "--untracked-files=all"])
        .map(|s| s.lines().any(|l| !l.trim().is_empty()))
        .unwrap_or(false);
    DivergenceInfo {
        branch,
        upstream,
        ahead,
        behind,
        local,
        remote,
        dirty,
        detached,
        has_upstream,
        rebasing: is_rebasing(repo),
        merging: is_merging(repo),
    }
}

#[tauri::command]
pub fn divergence_info(state: tauri::State<AppState>) -> Result<DivergenceInfo, String> {
    let repo = repo_path(&state)?;
    Ok(divergence_info_in(&repo))
}

#[derive(Serialize)]
pub struct PushedInfo {
    pub pushed: bool,
    pub branch: String,
    pub upstream: String,
    pub hash: String,
    pub short: String,
    pub subject: String,
}

fn pushed_info_in(repo: &Path) -> PushedInfo {
    let hash = run_git(Some(repo), &["rev-parse", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default();
    let short = if hash.is_empty() {
        String::new()
    } else {
        run_git(Some(repo), &["rev-parse", "--short", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default()
    };
    let subject = if hash.is_empty() {
        String::new()
    } else {
        run_git(Some(repo), &["log", "-1", "--format=%s"]).map(|s| s.trim().to_string()).unwrap_or_default()
    };
    match upstream_info(repo) {
        Some((branch, upstream)) => {
            // HEAD 已经包含在远端跟踪分支中，说明这次提交（或其后继）已经推送过
            let pushed = !hash.is_empty()
                && run_git(Some(repo), &["merge-base", "--is-ancestor", "HEAD", &upstream]).is_ok();
            PushedInfo { pushed, branch, upstream, hash, short, subject }
        }
        None => PushedInfo {
            pushed: false,
            branch: current_branch_name(repo),
            upstream: String::new(),
            hash,
            short,
            subject,
        },
    }
}

#[tauri::command]
pub fn commit_pushed_info(state: tauri::State<AppState>) -> Result<PushedInfo, String> {
    let repo = repo_path(&state)?;
    Ok(pushed_info_in(&repo))
}

#[tauri::command]
pub async fn rebase_continue(state: tauri::State<'_, AppState>) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        if !is_rebasing(&repo) {
            return Err(NetFailure::new("other", "当前没有正在进行的变基操作", ""));
        }
        run_git_action(&repo, &["rebase", "--continue"]).map(|_| "变基完成".to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?;
    Ok(sync_outcome(outcome))
}

#[tauri::command]
pub async fn rebase_abort(state: tauri::State<'_, AppState>) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        if !is_rebasing(&repo) {
            return Err(NetFailure::new("other", "当前没有正在进行的变基操作", ""));
        }
        run_git_action(&repo, &["rebase", "--abort"]).map(|_| "已中止变基，工作区已恢复".to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?;
    Ok(sync_outcome(outcome))
}

#[tauri::command]
pub async fn merge_continue(state: tauri::State<'_, AppState>) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        if !is_merging(&repo) {
            return Err(NetFailure::new("other", "当前没有正在进行的合并操作", ""));
        }
        run_git_action(&repo, &["merge", "--continue"]).map(|_| "合并完成".to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败：{e}"))?;
    Ok(sync_outcome(outcome))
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

// 远端地址转浏览器网页地址：http(s) 保留原协议去凭据，SSH/scp 形式转 https，去 .git 后缀
fn web_url(url: &str) -> Option<String> {
    let (scheme, host, path) = if let Some(idx) = url.find("://") {
        let scheme = &url[..idx];
        if scheme != "http" && scheme != "https" && scheme != "ssh" {
            return None;
        }
        let rest = &url[idx + 3..];
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i + 1..]),
            None => (rest, ""),
        };
        let host = match authority.rfind('@') {
            Some(i) => &authority[i + 1..],
            None => authority,
        };
        (if scheme == "ssh" { "https" } else { scheme }, host.to_string(), path.to_string())
    } else if let Some(at) = url.find('@') {
        let colon = url[at..].find(':')?;
        ("https", url[at + 1..at + colon].to_string(), url[at + colon + 1..].to_string())
    } else {
        return None;
    };
    if host.is_empty() {
        return None;
    }
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    Some(format!("{scheme}://{host}/{path}"))
}

#[tauri::command]
pub fn remote_web_url(path: String) -> Result<String, String> {
    let repo = Path::new(&path);
    let mut url = run_git(Some(repo), &["config", "--get", "remote.origin.url"]).unwrap_or_default();
    if url.trim().is_empty() {
        let remotes = run_git(Some(repo), &["remote"]).unwrap_or_default();
        let name = remotes.lines().next().unwrap_or("").trim().to_string();
        if name.is_empty() {
            return Err("当前仓库未配置远端".to_string());
        }
        url = run_git(Some(repo), &["config", "--get", &format!("remote.{name}.url")]).unwrap_or_default();
    }
    web_url(url.trim()).ok_or_else(|| "该远端地址无法转换为网页地址".to_string())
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

/// 索引里还有未合并条目（UU/AA 等）；--squash 冲突不会留下 MERGE_HEAD，靠它识别
fn has_unmerged_paths(repo: &Path) -> bool {
    run_git(Some(repo), &["ls-files", "-u"])
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

/// 「合并」对话框：把某个分支、标签或提交合并进当前分支。
/// 与 pull 不同，这里不访问远端，只做本地 git merge；结果沿用 SyncResult 结构，
/// 方便前端在冲突时直接接上已有的冲突横幅。
fn merge_branch_in(
    repo: &Path,
    source: &str,
    no_ff: bool,
    squash: bool,
    no_commit: bool,
    include_log: bool,
) -> SyncResult {
    let fail = |code: &str, message: &str, detail: &str| {
        SyncResult::from_failure(NetFailure::new(code, message, detail))
    };
    let src = source.trim();
    if src.is_empty() {
        return fail("other", "请选择要合并的分支、标签或提交", "");
    }
    if is_rebasing(repo) {
        return fail("in_progress", "变基还在进行中，请先完成或中止变基再合并", "");
    }
    if is_merging(repo) {
        return fail("in_progress", "合并还在进行中，请先解决冲突并继续合并，或中止合并", "");
    }
    if is_detached(repo) {
        return fail("detached", "当前是分离 HEAD 状态，请先切回或新建一个分支再合并", "");
    }
    // --squash 自带「不自动提交」语义，且与 --no-ff / --no-commit 互斥
    let no_ff = no_ff && !squash;
    let no_commit = no_commit && !squash;

    let mut args: Vec<&str> = vec!["merge"];
    // 无终端时 git merge 可能尝试打开编辑器；--squash / --no-commit 本就不生成提交
    if !squash && !no_commit { args.push("--no-edit"); }
    if no_ff { args.push("--no-ff"); }
    if squash { args.push("--squash"); }
    if no_commit { args.push("--no-commit"); }
    // 「包括被合并提交的信息内容」：在合并提交说明里附上被合并提交的短日志
    if include_log && !squash { args.push("--log"); }
    args.push(src);

    let out = match run_git(Some(repo), &args) {
        Ok(s) => s,
        Err(e) => {
            let raw = e.trim().to_string();
            let low = raw.to_lowercase();
            if is_merging(repo) || has_unmerged_paths(repo) || low.contains("automatic merge failed") || low.contains("conflict") {
                let msg = if squash {
                    "合并出现冲突，请在编辑器中解决冲突并暂存文件，再手动提交（压缩合并不生成合并提交）"
                } else {
                    "合并出现冲突，请解决冲突并暂存文件，再点「继续合并」"
                };
                return fail("conflict", msg, &raw);
            }
            if low.contains("local changes") || low.contains("would be overwritten") || low.contains("untracked working tree files") {
                return fail("dirty", "工作区有未提交的改动，请先提交或贮藏后再合并", &raw);
            }
            if low.contains("not something we can merge") || low.contains("unknown revision") || low.contains("bad revision") || low.contains("not a valid object name") {
                return fail("not_found", "找不到要合并的分支、标签或提交", &raw);
            }
            return fail("other", &format!("合并失败：{}", brief_err(&raw)), &raw);
        }
    };
    if out.to_lowercase().contains("already up to date") {
        return SyncResult::ok("已经是最新，没有需要合并的提交");
    }
    let branch = current_branch_name(repo);
    let mut msg = format!("已把「{src}」合并到「{branch}」");
    if squash { msg.push_str("（改动已暂存，需手动提交）"); }
    else if no_commit { msg.push_str("（改动已放入工作区，需手动提交）"); }
    SyncResult::ok(msg)
}

#[tauri::command]
pub fn merge_branch(
    source: String,
    no_ff: Option<bool>,
    squash: Option<bool>,
    no_commit: Option<bool>,
    include_log: Option<bool>,
    state: tauri::State<AppState>,
) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    Ok(merge_branch_in(
        &repo,
        &source,
        no_ff.unwrap_or(false),
        squash.unwrap_or(false),
        no_commit.unwrap_or(false),
        include_log.unwrap_or(false),
    ))
}

/// 「用变基代替合并」：把当前分支的提交重放到来源提交之上（不访问远端）。
fn rebase_onto_in(repo: &Path, source: &str) -> SyncResult {
    let fail = |code: &str, message: &str, detail: &str| {
        SyncResult::from_failure(NetFailure::new(code, message, detail))
    };
    let src = source.trim();
    if src.is_empty() { return fail("other", "请选择要变基到的提交", ""); }
    if is_rebasing(repo) { return fail("in_progress", "变基还在进行中，请先完成或中止本次变基", ""); }
    if is_merging(repo) { return fail("in_progress", "合并还在进行中，请先解决冲突并继续合并，或中止合并", ""); }
    if is_detached(repo) { return fail("detached", "当前是分离 HEAD 状态，请先切回或新建一个分支再变基", ""); }

    match run_git(Some(repo), &["rebase", src]) {
        Ok(out) => {
            if out.to_lowercase().contains("up to date") {
                SyncResult::ok("当前分支已经在来源提交之上，无需变基")
            } else {
                SyncResult::ok(format!("已把当前分支变基到「{src}」"))
            }
        }
        Err(e) => {
            let raw = e.trim().to_string();
            let low = raw.to_lowercase();
            if is_rebasing(repo) || has_unmerged_paths(repo) || low.contains("conflict") {
                return fail("conflict", "变基出现冲突，请解决冲突并暂存文件，再点「继续变基」", &raw);
            }
            if low.contains("unstaged changes") || low.contains("uncommitted changes") || low.contains("cannot rebase") || low.contains("would be overwritten") {
                return fail("dirty", "工作区有未提交的改动，请先提交或贮藏后再变基", &raw);
            }
            if low.contains("unknown revision") || low.contains("bad revision") || low.contains("invalid upstream") || low.contains("not a valid object name") {
                return fail("not_found", "找不到要变基到的提交", &raw);
            }
            fail("other", &format!("变基失败：{}", brief_err(&raw)), &raw)
        }
    }
}

#[tauri::command]
pub fn rebase_onto(source: String, state: tauri::State<AppState>) -> Result<SyncResult, String> {
    let repo = repo_path(&state)?;
    Ok(rebase_onto_in(&repo, &source))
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
    pub has_remote: bool,
    pub entries: Vec<FileEntry>,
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

// 分离 HEAD 没有上游：找指在 HEAD 同一提交且配置了上游的本地分支，用它的上游算领先/落后（Sourcetree 同款）
fn is_detached(repo: &Path) -> bool {
    run_git(Some(repo), &["symbolic-ref", "-q", "HEAD"]).is_err()
}

fn detached_tracking_branch(repo: &Path) -> Option<(String, String)> {
    let out = run_git(Some(repo), &["branch", "--points-at", "HEAD", "--format=%(refname:short)%09%(upstream:short)"]).ok()?;
    for line in out.lines() {
        let (name, up) = line.split_once('\t').unwrap_or((line, ""));
        let (name, up) = (name.trim(), up.trim());
        if !name.is_empty() && !up.is_empty() {
            return Some((name.to_string(), up.to_string()));
        }
    }
    None
}

fn detached_ab(repo: &Path) -> (u32, u32) {
    if let Some((_, up)) = detached_tracking_branch(repo) {
        if let Ok(s) = run_git(Some(repo), &["rev-list", "--left-right", "--count", &format!("{up}...HEAD")]) {
            let mut it = s.split_whitespace();
            let b = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let a = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            return (a, b);
        }
    }
    (0, 0)
}

fn badge_entries(out: &str) -> Vec<FileEntry> {
    let mut entries = Vec::new();
    for line in out.lines() {
        if let Some(path) = line.strip_prefix("? ") {
            entries.push(FileEntry { path: path.trim_matches('"').to_string(), x: '?', y: '?' });
            continue;
        }
        let (xy, path) = if line.starts_with("1 ") {
            let mut it = line.splitn(9, ' ');
            it.next();
            let xy = it.next().unwrap_or("");
            (xy, it.nth(6))
        } else if line.starts_with("2 ") {
            let mut it = line.splitn(10, ' ');
            it.next();
            let xy = it.next().unwrap_or("");
            (xy, it.nth(7).map(|p| p.split('\t').next().unwrap_or(p)))
        } else if line.starts_with("u ") {
            let mut it = line.splitn(11, ' ');
            it.next();
            let xy = it.next().unwrap_or("");
            (xy, it.nth(8))
        } else {
            continue;
        };
        if let Some(path) = path {
            let path = if let Some(pos) = path.find(" -> ") { &path[pos + 4..] } else { path };
            let mut chars = xy.chars();
            entries.push(FileEntry {
                path: path.trim_matches('"').to_string(),
                x: norm_xy(chars.next()),
                y: norm_xy(chars.next()),
            });
        }
    }
    entries
}

fn repo_has_remote(repo: &Path) -> bool {
    let cfg = repo.join(".git").join("config");
    if let Ok(text) = std::fs::read_to_string(&cfg) {
        if text.lines().any(|l| l.trim_start().starts_with("[remote ")) { return true; }
    }
    run_git(Some(repo), &["remote"]).map(|s| !s.trim().is_empty()).unwrap_or(false)
}

fn compute_repo_badges(repo: &Path) -> Option<RepoBadges> {
    let out = run_git(Some(repo), &["-c", "core.quotepath=false", "status", "--porcelain=v2", "--branch", "--untracked-files=all"]).ok()?;
    let (changes, mut ahead, mut behind) = parse_badges(&out);
    if out.lines().any(|l| l == "# branch.head (detached)") {
        let (a, b) = detached_ab(repo);
        ahead = a;
        behind = b;
    }
    let entries = badge_entries(&out);
    let has_remote = repo_has_remote(repo);
    Some(RepoBadges { path: repo.to_string_lossy().into_owned(), changes, ahead, behind, has_remote, entries })
}

#[tauri::command]
pub async fn repo_badges(paths: Vec<String>) -> Result<Vec<RepoBadges>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dirs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).filter(|p| p.is_dir()).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut indexed = Vec::new();
        std::thread::scope(|s| {
            let workers = dirs.len().min(4);
            let mut handles = Vec::new();
            for _ in 0..workers {
                let next = &next;
                let dirs = &dirs;
                handles.push(s.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= dirs.len() { break; }
                        if let Some(b) = compute_repo_badges(&dirs[i]) { local.push((i, b)); }
                    }
                    local
                }));
            }
            for h in handles {
                if let Ok(mut part) = h.join() { indexed.append(&mut part); }
            }
        });
        indexed.sort_by_key(|(i, _)| *i);
        Ok(indexed.into_iter().map(|(_, b)| b).collect())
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
    if is_detached(&repo) {
        return PullResult { path: p.to_string(), ok: false, error: "当前处于分离 HEAD，请先切换到本地分支后再拉取".to_string() };
    }
    // 批量拉取只做快进，遇到分叉明确报错，避免在后台产生合并提交或卡在冲突状态
    match run_git_net_raw(Some(&repo), &["-c", "pull.ff=only", "pull", "--ff-only", "--no-rebase"], NET_TIMEOUT_SECS) {
        Ok(_) => PullResult { path: p.to_string(), ok: true, error: String::new() },
        Err(e) => {
            let error = if e.code == "diverged" {
                "本地与远端已分叉，请打开仓库后选择「变基后同步」或「合并后同步」".to_string()
            } else {
                e.message
            };
            PullResult { path: p.to_string(), ok: false, error }
        }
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
    fn detached_head_blocks_pull_and_translates_error() {
        let dir = temp_repo("detached-pull");
        assert!(!is_detached(&dir));
        run_git(Some(&dir), &["checkout", "--detach"]).unwrap();
        assert!(is_detached(&dir));
        assert!(summarize(&dir).unwrap().detached);
        let pr = pull_repo_path(&dir.to_string_lossy());
        assert!(!pr.ok);
        assert!(pr.error.contains("分离 HEAD"), "实际：{}", pr.error);
        let msg = friendly_net_error("You are not currently on a branch. Please specify which branch you want to merge with.");
        assert!(msg.contains("分离 HEAD"), "实际：{msg}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_only_marks_unpulled_commits() {
        let dir = temp_repo("remote-only");
        let bare = std::env::temp_dir().join(format!("gitdesk-test-{}-ro-bare", std::process::id()));
        let _ = std::fs::remove_dir_all(&bare);
        std::fs::create_dir_all(&bare).unwrap();
        run_git(Some(&bare), &["init", "--bare"]).unwrap();
        let bare_str = bare.to_string_lossy().to_string();
        run_git(Some(&dir), &["remote", "add", "origin", &bare_str]).unwrap();
        run_git(Some(&dir), &["push", "-u", "origin", "main"]).unwrap();

        std::fs::write(dir.join("c2.txt"), "c2\n").unwrap();
        run_git(Some(&dir), &["add", "c2.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "remote-ahead"]).unwrap();
        run_git(Some(&dir), &["push", "origin", "main"]).unwrap();
        run_git(Some(&dir), &["reset", "--hard", "HEAD~1"]).unwrap();

        let page = read_log_from(&dir, 0, 10, "all", true, "topo").unwrap();
        let ahead = page.commits.iter().find(|c| c.subject == "remote-ahead").unwrap();
        assert!(ahead.remote_only);
        let local = page.commits.iter().find(|c| c.subject != "remote-ahead").unwrap();
        assert!(!local.remote_only);

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn summary_rev_tracks_external_changes() {
        let dir = temp_repo("summary-rev");
        let base = summarize(&dir).unwrap().rev;
        assert!(!base.is_empty());
        assert_eq!(base, summarize(&dir).unwrap().rev, "无改动时指纹应稳定");

        std::fs::write(dir.join("work.txt"), "wip\n").unwrap();
        let dirty = summarize(&dir).unwrap().rev;
        assert_ne!(base, dirty, "工作区改动应改变指纹");

        commit_file(&dir, "work.txt", "done\n", "second");
        let committed = summarize(&dir).unwrap().rev;
        assert_ne!(dirty, committed, "新提交应改变指纹");

        run_git(Some(&dir), &["tag", "v1"]).unwrap();
        let tagged = summarize(&dir).unwrap().rev;
        assert_ne!(committed, tagged, "标签变动应改变指纹");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detached_pull_reattaches_branch_and_pulls() {
        let dir = temp_repo("detach-pull-src");
        let bare = std::env::temp_dir().join(format!("gitdesk-test-{}-bare", std::process::id()));
        let _ = std::fs::remove_dir_all(&bare);
        std::fs::create_dir_all(&bare).unwrap();
        run_git(Some(&bare), &["init", "--bare"]).unwrap();
        let bare_str = bare.to_string_lossy().to_string();
        run_git(Some(&dir), &["remote", "add", "origin", &bare_str]).unwrap();
        run_git(Some(&dir), &["push", "-u", "origin", "main"]).unwrap();

        run_git(Some(&dir), &["checkout", "-b", "adv"]).unwrap();
        std::fs::write(dir.join("c.txt"), "c\n").unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "advance"]).unwrap();
        run_git(Some(&dir), &["push", "origin", "adv:main"]).unwrap();
        run_git(Some(&dir), &["checkout", "main"]).unwrap();
        run_git(Some(&dir), &["checkout", "--detach"]).unwrap();
        run_git(Some(&dir), &["fetch", "origin"]).unwrap();
        assert!(is_detached(&dir));
        assert_eq!(summarize(&dir).unwrap().behind, 1);

        pull_local_strategy(&dir, "ff", true).unwrap();
        assert!(!is_detached(&dir));
        assert_eq!(summarize(&dir).unwrap().branch, "main");
        assert_eq!(summarize(&dir).unwrap().behind, 0);

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }

    fn remote_pair(label: &str) -> (PathBuf, PathBuf) {
        let local = temp_repo(label);
        let bare = std::env::temp_dir().join(format!("gitdesk-test-{}-{}-bare", std::process::id(), label));
        let _ = std::fs::remove_dir_all(&bare);
        std::fs::create_dir_all(&bare).unwrap();
        run_git(Some(&bare), &["init", "--bare"]).unwrap();
        let bare_str = bare.to_string_lossy().to_string();
        run_git(Some(&local), &["remote", "add", "origin", &bare_str]).unwrap();
        run_git(Some(&local), &["add", "-A"]).unwrap();
        run_git(Some(&local), &["commit", "-m", "init: first"]).ok();
        run_git(Some(&local), &["push", "-u", "origin", "main"]).unwrap();
        (local, bare)
    }

    fn clone_peer(bare: &Path, label: &str) -> PathBuf {
        let peer = std::env::temp_dir().join(format!("gitdesk-test-{}-{}-peer", std::process::id(), label));
        let _ = std::fs::remove_dir_all(&peer);
        run_git(None, &["clone", &bare.to_string_lossy(), &peer.to_string_lossy()]).unwrap();
        run_git(Some(&peer), &["config", "user.email", "p@t.t"]).unwrap();
        run_git(Some(&peer), &["config", "user.name", "Peer"]).unwrap();
        peer
    }

    fn commit_file(repo: &Path, name: &str, body: &str, msg: &str) -> String {
        std::fs::write(repo.join(name), body).unwrap();
        run_git(Some(repo), &["add", name]).unwrap();
        run_git(Some(repo), &["commit", "-m", msg]).unwrap();
        run_git(Some(repo), &["rev-parse", "HEAD"]).unwrap().trim().to_string()
    }

    #[test]
    fn divergence_info_and_explicit_pull_strategies() {
        let (local, bare) = remote_pair("diverge");
        let peer = clone_peer(&bare, "diverge");
        commit_file(&peer, "remote.txt", "remote\n", "remote change");
        run_git(Some(&peer), &["push", "origin", "main"]).unwrap();
        commit_file(&local, "local.txt", "local\n", "local change");
        run_git(Some(&local), &["fetch", "origin"]).unwrap();

        let info = divergence_info_in(&local);
        assert!(info.has_upstream);
        assert_eq!(info.upstream, "origin/main");
        assert_eq!((info.ahead, info.behind), (1, 1));
        assert_eq!(info.local[0].subject, "local change");
        assert_eq!(info.remote[0].subject, "remote change");

        let err = run_git_net_raw(Some(&local), &["push"], NET_TIMEOUT_SECS).unwrap_err();
        assert_eq!(err.code, "rejected", "{}", err.detail);
        let err = pull_local_strategy(&local, "ff", true).unwrap_err();
        assert_eq!(err.code, "diverged", "{}", err.detail);

        pull_local_strategy(&local, "rebase", true).unwrap();
        assert!(local.join("remote.txt").exists());
        assert!(local.join("local.txt").exists());
        let info = divergence_info_in(&local);
        assert_eq!((info.ahead, info.behind), (1, 0));
        assert_eq!(info.remote.len(), 0);
        run_git_net_raw(Some(&local), &["push"], NET_TIMEOUT_SECS).unwrap();
        let info = divergence_info_in(&local);
        assert_eq!((info.ahead, info.behind), (0, 0));

        let _ = std::fs::remove_dir_all(&local);
        let _ = std::fs::remove_dir_all(&peer);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn merge_strategy_creates_merge_commit() {
        let (local, bare) = remote_pair("mergepull");
        let peer = clone_peer(&bare, "mergepull");
        commit_file(&peer, "remote.txt", "remote\n", "remote change");
        run_git(Some(&peer), &["push", "origin", "main"]).unwrap();
        commit_file(&local, "local.txt", "local\n", "local change");
        run_git(Some(&local), &["fetch", "origin"]).unwrap();
        pull_local_strategy(&local, "merge", true).unwrap();
        let parents = run_git(Some(&local), &["rev-list", "--parents", "-n", "1", "HEAD"]).unwrap();
        assert_eq!(parents.split_whitespace().count(), 3, "应生成一个合并提交：{parents}");
        let info = divergence_info_in(&local);
        assert_eq!((info.ahead, info.behind), (2, 0));

        let _ = std::fs::remove_dir_all(&local);
        let _ = std::fs::remove_dir_all(&peer);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn pushed_info_tracks_unpushed_and_amended_commits() {
        let (local, bare) = remote_pair("pushedinfo");
        let head = run_git(Some(&local), &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        let info = pushed_info_in(&local);
        assert!(info.pushed);
        assert_eq!(info.upstream, "origin/main");
        assert_eq!(info.hash, head);

        let next = commit_file(&local, "next.txt", "next\n", "local only");
        let info = pushed_info_in(&local);
        assert!(!info.pushed);
        assert_eq!(info.hash, next);

        run_git(Some(&local), &["push", "origin", "main"]).unwrap();
        assert!(pushed_info_in(&local).pushed);

        run_git(Some(&local), &["commit", "--amend", "-m", "local only amended"]).unwrap();
        let info = pushed_info_in(&local);
        assert!(!info.pushed, "amend 后 HEAD 不再包含在远端分支中");
        assert_eq!(info.subject, "local only amended");

        let _ = std::fs::remove_dir_all(&local);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn rebase_conflict_is_classified_and_can_be_aborted() {
        let (local, bare) = remote_pair("rebaseconflict");
        let peer = clone_peer(&bare, "rebaseconflict");
        std::fs::write(peer.join("a.txt"), "peer version\n").unwrap();
        run_git(Some(&peer), &["add", "a.txt"]).unwrap();
        run_git(Some(&peer), &["commit", "-m", "peer edits a"]).unwrap();
        run_git(Some(&peer), &["push", "origin", "main"]).unwrap();
        std::fs::write(local.join("a.txt"), "local version\n").unwrap();
        run_git(Some(&local), &["add", "a.txt"]).unwrap();
        run_git(Some(&local), &["commit", "-m", "local edits a"]).unwrap();
        run_git(Some(&local), &["fetch", "origin"]).unwrap();

        let err = pull_local_strategy(&local, "rebase", true).unwrap_err();
        assert_eq!(err.code, "conflict", "{}", err.detail);
        let sum = summarize(&local).unwrap();
        assert!(sum.rebasing);
        assert!(divergence_info_in(&local).rebasing);

        run_git_action(&local, &["rebase", "--abort"]).unwrap();
        let sum = summarize(&local).unwrap();
        assert!(!sum.rebasing);
        assert_eq!((sum.ahead, sum.behind), (1, 1));

        let _ = std::fs::remove_dir_all(&local);
        let _ = std::fs::remove_dir_all(&peer);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn rebase_conflict_can_be_resolved_and_continued() {
        let (local, bare) = remote_pair("rebasecontinue");
        let peer = clone_peer(&bare, "rebasecontinue");
        std::fs::write(peer.join("a.txt"), "peer version\n").unwrap();
        run_git(Some(&peer), &["add", "a.txt"]).unwrap();
        run_git(Some(&peer), &["commit", "-m", "peer edits a"]).unwrap();
        run_git(Some(&peer), &["push", "origin", "main"]).unwrap();
        std::fs::write(local.join("a.txt"), "local version\n").unwrap();
        run_git(Some(&local), &["add", "a.txt"]).unwrap();
        run_git(Some(&local), &["commit", "-m", "local edits a"]).unwrap();
        run_git(Some(&local), &["fetch", "origin"]).unwrap();

        let err = pull_local_strategy(&local, "rebase", true).unwrap_err();
        assert_eq!(err.code, "conflict");
        // 未解决时继续变基仍应报告冲突，不能误判为成功
        let again = run_git_action(&local, &["rebase", "--continue"]).unwrap_err();
        assert_eq!(again.code, "conflict", "{}", again.detail);

        std::fs::write(local.join("a.txt"), "resolved\n").unwrap();
        run_git(Some(&local), &["add", "a.txt"]).unwrap();
        run_git_action(&local, &["rebase", "--continue"]).unwrap();
        let sum = summarize(&local).unwrap();
        assert!(!sum.rebasing);
        assert_eq!((sum.ahead, sum.behind), (1, 0));
        let msg = run_git(Some(&local), &["log", "-1", "--format=%s"]).unwrap();
        assert_eq!(msg.trim(), "local edits a");

        let _ = std::fs::remove_dir_all(&local);
        let _ = std::fs::remove_dir_all(&peer);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn merge_conflict_can_be_resolved_and_continued() {
        let (local, bare) = remote_pair("mergecontinue");
        let peer = clone_peer(&bare, "mergecontinue");
        std::fs::write(peer.join("a.txt"), "peer version\n").unwrap();
        run_git(Some(&peer), &["add", "a.txt"]).unwrap();
        run_git(Some(&peer), &["commit", "-m", "peer edits a"]).unwrap();
        run_git(Some(&peer), &["push", "origin", "main"]).unwrap();
        std::fs::write(local.join("a.txt"), "local version\n").unwrap();
        run_git(Some(&local), &["add", "a.txt"]).unwrap();
        run_git(Some(&local), &["commit", "-m", "local edits a"]).unwrap();
        run_git(Some(&local), &["fetch", "origin"]).unwrap();

        let err = pull_local_strategy(&local, "merge", true).unwrap_err();
        assert_eq!(err.code, "conflict", "{}", err.detail);
        assert!(summarize(&local).unwrap().merging);
        let again = run_git_action(&local, &["merge", "--continue"]).unwrap_err();
        assert_eq!(again.code, "conflict", "{}", again.detail);

        std::fs::write(local.join("a.txt"), "resolved\n").unwrap();
        run_git(Some(&local), &["add", "a.txt"]).unwrap();
        run_git_action(&local, &["merge", "--continue"]).unwrap();
        let sum = summarize(&local).unwrap();
        assert!(!sum.merging);
        assert_eq!((sum.ahead, sum.behind), (2, 0));

        let _ = std::fs::remove_dir_all(&local);
        let _ = std::fs::remove_dir_all(&peer);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn classifies_common_git_failures() {
        assert_eq!(classify_net_failure("! [rejected] main -> main (non-fast-forward)").code, "rejected");
        assert_eq!(classify_net_failure("fatal: Need to specify how to reconcile divergent branches").code, "diverged");
        assert_eq!(classify_net_failure("CONFLICT (content): Merge conflict in a.txt\nAutomatic merge failed").code, "conflict");
        assert_eq!(classify_net_failure("error: Your local changes to the following files would be overwritten by merge").code, "dirty");
        assert_eq!(classify_net_failure("fatal: Authentication failed for 'https://example.com/x.git'").code, "auth");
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
        assert!(!s.has_remote);
        run_git(Some(&dir), &["remote", "add", "origin", "https://example.com/demo.git"]).unwrap();
        assert!(summarize(&dir).unwrap().has_remote);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn summarize_reports_branch_for_unborn_repo() {
        let dir = std::env::temp_dir().join(format!("gitdesk-test-unborn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run_git(Some(&dir), &["init", "-b", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "draft\n").unwrap();
        let s = summarize(&dir).unwrap();
        assert_eq!(s.branch, "main");
        assert_eq!(s.changes, 1);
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
    fn web_url_variants() {
        assert_eq!(
            web_url("http://117.72.202.14:30218/tino-oa/tino-cloud-frontend.git").as_deref(),
            Some("http://117.72.202.14:30218/tino-oa/tino-cloud-frontend")
        );
        assert_eq!(
            web_url("https://alice:secret@git.example.com/team/app.git").as_deref(),
            Some("https://git.example.com/team/app")
        );
        assert_eq!(web_url("git@github.com:org/repo.git").as_deref(), Some("https://github.com/org/repo"));
        assert_eq!(
            web_url("ssh://git@host.example.com:2222/org/repo.git").as_deref(),
            Some("https://host.example.com:2222/org/repo")
        );
        assert_eq!(web_url("https://git.example.com/team/app").as_deref(), Some("https://git.example.com/team/app"));
        assert_eq!(web_url("/opt/repos/local"), None);
        assert_eq!(web_url("file:///opt/repos/local"), None);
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
        let e = badge_entries(out);
        assert_eq!(e.len(), 3);
        assert_eq!((e[1].x, e[1].y), ('R', ' '));
        assert_eq!(&e[2].path, "untracked.txt");
        let real_rename = "2 R. N... 100644 100644 100644 1111111 2222222 R100 new name.txt\told name.txt\n";
        let re = badge_entries(real_rename);
        assert_eq!(re[0].path, "new name.txt");
    }

    #[test]
    fn empty_repo_log_is_empty_not_error() {
        let dir = std::env::temp_dir().join(format!("gitdesk-test-{}-empty", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run_git(Some(&dir), &["init", "-b", "main"]).unwrap();
        let commits = read_log(&dir, 50, "all", true, "topo").unwrap();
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
        let fmt = "%(refname)%09%(refname:short)%09%(objectname)%09%(HEAD)";
        let out = run_git(Some(&dir), &["for-each-ref", "refs/heads", &format!("--format={fmt}")]).unwrap();
        let mut infos = Vec::new();
        parse_branch_lines(&out, "local", &mut infos);
        let names: Vec<&str> = infos.iter().map(|b| b.name.as_str()).collect();
        assert!(names.contains(&"main"));
        assert!(names.contains(&"feature/x"));
        assert_eq!(infos.iter().find(|b| b.current).map(|b| b.name.as_str()), Some("main"));
        assert!(infos.iter().all(|b| !b.hash.is_empty()), "尖端哈希应来自 %(objectname)");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn branch_lines_skip_remote_head_symbolic_ref() {
        // origin/HEAD 的 refname:short 是 "origin"，旧逻辑用短名过滤会漏掉它，
        // 导致远端树计数为 2 但展开只有 1 个真实分支。
        let out = "refs/remotes/origin/HEAD\torigin\tabc123\t \nrefs/remotes/origin/master\torigin/master\tdef456\t ";
        let mut infos = Vec::new();
        parse_branch_lines(out, "remote", &mut infos);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].name, "origin/master");
        assert_eq!(infos[0].hash, "def456");
        assert!(!infos[0].current);
    }

    #[test]
    fn stash_save_list_apply_drop_roundtrip() {
        let dir = temp_repo("stash_roundtrip");
        assert!(std::fs::read_to_string(dir.join("a.txt")).unwrap().contains("world"));
        let msg = stash_save_in(&dir, Some("临时保存"), false, false).unwrap();
        assert!(msg.contains("临时保存"));
        let list = stash_list_in(&dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].reflog, "stash@{0}");
        assert!(list[0].message.contains("临时保存"));
        assert!(!std::fs::read_to_string(dir.join("a.txt")).unwrap().contains("world"));
        let applied = stash_action_in(&dir, "apply", &list[0].reflog, false).unwrap();
        assert!(applied.contains("保留"));
        assert!(std::fs::read_to_string(dir.join("a.txt")).unwrap().contains("world"));
        assert_eq!(stash_list_in(&dir).unwrap().len(), 1, "apply 应保留贮藏记录");
        stash_action_in(&dir, "drop", "stash@{0}", false).unwrap();
        assert!(stash_list_in(&dir).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stash_save_without_changes_reports_nothing_to_do() {
        let dir = temp_repo("stash_clean");
        stash_save_in(&dir, None, false, false).unwrap();
        assert_eq!(stash_save_in(&dir, None, false, false).unwrap(), "工作区没有改动，无需贮藏");
        assert_eq!(stash_list_in(&dir).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stash_save_keep_index_leaves_staged_changes() {
        let dir = temp_repo("stash_keep_index");
        // temp_repo 里 a.txt 是未暂存改动、b.txt 是已暂存新增
        let msg = stash_save_in(&dir, Some("只收起未暂存"), true, false).unwrap();
        assert!(msg.contains("保留暂存"));
        assert!(!std::fs::read_to_string(dir.join("a.txt")).unwrap().contains("world"), "未暂存改动应收起");
        let status = run_git(Some(&dir), &["status", "--porcelain"]).unwrap();
        assert!(status.contains("A  b.txt"), "暂存区改动应保留，实际：{status}");
        let list = stash_list_in(&dir).unwrap();
        assert_eq!(list.len(), 1);
        assert!(!list[0].hash.is_empty(), "应带短哈希");
        assert!(list[0].time > 0, "应带创建时间");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stash_files_and_diff_cover_tracked_and_untracked() {
        let dir = temp_repo("stash_files");
        std::fs::write(dir.join("new-untracked.txt"), "brand new\n").unwrap();
        stash_save_in(&dir, Some("含未跟踪"), false, true).unwrap();
        assert!(!dir.join("new-untracked.txt").exists(), "未跟踪文件应收起");
        let files = stash_files_in(&dir, "stash@{0}").unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert!(paths.contains(&"a.txt"), "应含已跟踪改动：{paths:?}");
        assert!(paths.contains(&"b.txt"), "应含已暂存改动：{paths:?}");
        assert!(paths.contains(&"new-untracked.txt"), "应含未跟踪文件：{paths:?}");
        let diff = stash_diff_in(&dir, "stash@{0}", "a.txt", None).unwrap();
        assert!(diff.contains("+world"), "已跟踪文件应返回差异：{diff}");
        let new_diff = stash_diff_in(&dir, "stash@{0}", "new-untracked.txt", None).unwrap();
        assert!(new_diff.contains("+brand new"), "未跟踪文件应返回新增内容：{new_diff}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stash_apply_reindex_restores_index() {
        let dir = temp_repo("stash_reindex");
        stash_save_in(&dir, None, false, false).unwrap();
        stash_action_in(&dir, "apply", "stash@{0}", true).unwrap();
        let status = run_git(Some(&dir), &["status", "--porcelain"]).unwrap();
        assert!(status.contains("A  b.txt"), "--index 应恢复暂存状态，实际：{status}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_v2_parses_rename_and_spaces() {
        let out = "# branch.oid 1234567890abcdef\n# branch.head main\n# branch.ab +2 -1\n2 R. N... 100644 100644 100644 1111111 2222222 old name.txt -> new name.txt\n? folder/new file.txt\n";
        let info = parse_status_info(out.to_string());
        assert_eq!(info.branch, "main");
        assert_eq!((info.ahead, info.behind), (2, 1));
        assert_eq!(info.entries.len(), 2);
        assert_eq!(info.entries[0].path, "new name.txt");
        assert_eq!((info.entries[0].x, info.entries[0].y), ('R', ' '), "porcelain v2 的 '.' 应归一成空格");
        assert_eq!(info.entries[1].path, "folder/new file.txt");
    }

    #[test]
    fn status_v2_dot_means_unmodified_side() {
        // 未暂存修改是 ".M"、已暂存是 "M."，归一后分别是 (' ', 'M') 与 ('M', ' ')
        let out = "1 .M N... 100644 100644 100644 a b work.txt\n1 M. N... 100644 100644 100644 a b staged.txt\n1 MM N... 100644 100644 100644 a b both.txt\n";
        let info = parse_status_info(out.to_string());
        let get = |p: &str| {
            let e = info.entries.iter().find(|e| e.path == p).unwrap();
            (e.x, e.y)
        };
        assert_eq!(get("work.txt"), (' ', 'M'));
        assert_eq!(get("staged.txt"), ('M', ' '));
        assert_eq!(get("both.txt"), ('M', 'M'));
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
    fn unstage_works_before_first_commit() {
        let dir = std::env::temp_dir().join(format!("gitdesk-test-unstage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run_git(Some(&dir), &["init", "-b", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "draft\n").unwrap();
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        unstage_in(&dir, &["a.txt".into()]).unwrap();
        let entries = read_status(&dir).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!((entries[0].x, entries[0].y), ('?', '?'), "取消暂存后应回到未跟踪");
        assert!(dir.join("a.txt").exists(), "取消暂存不应删除本地文件");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_lists_files_inside_untracked_directories() {
        let dir = temp_repo("untracked-dir");
        std::fs::create_dir_all(dir.join("css")).unwrap();
        std::fs::write(dir.join("css/a.css"), "body{}\n").unwrap();
        std::fs::write(dir.join("css/b.css"), "p{}\n").unwrap();
        let entries = read_status(&dir).unwrap();
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"css/a.css"), "应展开未跟踪目录，实际：{paths:?}");
        assert!(paths.contains(&"css/b.css"));
        assert!(!paths.contains(&"css/"), "不应返回折叠的目录条目");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_last_commit_soft_resets_and_keeps_staged() {
        let dir = temp_repo("undo");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let hash = reset_last_commit(&dir).unwrap();
        assert!(!hash.trim().is_empty());
        let subject = run_git(Some(&dir), &["log", "-1", "--pretty=format:%s"]).unwrap();
        assert_eq!(subject.trim(), "init: first");
        let staged = run_git(Some(&dir), &["diff", "--cached", "--name-only"]).unwrap();
        assert!(staged.contains("a.txt"), "撤销后改动应保留在暂存区：{staged}");
        let err = reset_last_commit(&dir).unwrap_err();
        assert!(err.contains("没有可撤销的上一次提交"), "根提交不可撤销：{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignore_directory_writes_trailing_slash_pattern() {
        let dir = temp_repo("ignore-dir");
        std::fs::create_dir_all(dir.join("build/sub")).unwrap();
        std::fs::write(dir.join("build/sub/out.js"), "x\n").unwrap();
        assert_eq!(ignore_in(&dir, &["build/".into()]).unwrap(), 1);
        let gi = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gi.contains("/build/\n"), "目录应写入带尾斜杠的规则：{gi}");
        let entries = read_status(&dir).unwrap();
        assert!(entries.iter().all(|e| !e.path.starts_with("build/")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignore_appends_patterns_and_dedupes() {
        let dir = temp_repo("ignore");
        std::fs::write(dir.join("draft 1.txt"), "x\n").unwrap();
        std::fs::create_dir_all(dir.join("tmp")).unwrap();
        std::fs::write(dir.join("tmp/a[1].txt"), "x\n").unwrap();
        let n = ignore_in(&dir, &["draft 1.txt".into(), "tmp/a[1].txt".into()]).unwrap();
        assert_eq!(n, 2);
        let gi = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gi.contains("/draft 1.txt"), "保留文件名空格：{gi}");
        assert!(gi.contains("/tmp/a\\[1\\].txt"), "转义通配字符：{gi}");
        assert_eq!(ignore_in(&dir, &["draft 1.txt".into()]).unwrap(), 0);
        let status = read_status(&dir).unwrap();
        assert!(status.iter().all(|e| e.path != "draft 1.txt" && e.path != "tmp/a[1].txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stop_tracking_keeps_working_file() {
        let dir = temp_repo("stoptrack");
        stop_tracking_in(&dir, &["a.txt".into()]).unwrap();
        assert!(dir.join("a.txt").exists(), "停止追踪不应删除本地文件");
        assert!(run_git(Some(&dir), &["ls-files", "--error-unmatch", "--", "a.txt"]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_deletes_tracked_and_untracked_files() {
        let dir = temp_repo("remove");
        std::fs::write(dir.join("u.txt"), "u\n").unwrap();
        remove_in(&dir, &["a.txt".into(), "u.txt".into()]).unwrap();
        assert!(!dir.join("a.txt").exists());
        assert!(!dir.join("u.txt").exists());
        let status = read_status(&dir).unwrap();
        assert!(status.iter().any(|e| e.path == "a.txt" && e.x == 'D'));
        assert!(status.iter().all(|e| e.path != "u.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_restores_tracked_file_to_head() {
        let dir = temp_repo("reset");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        reset_in(&dir, &["a.txt".into()]).unwrap();
        let content = std::fs::read_to_string(dir.join("a.txt")).unwrap();
        assert_eq!(content, "hello\n");
        let status = read_status(&dir).unwrap();
        assert!(status.iter().all(|e| e.path != "a.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn show_file_at_commit_writes_commit_version() {
        let dir = temp_repo("showfile");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let hash = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let out = file_at_commit_to_temp(&dir, hash.trim(), "a.txt").unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "hello\nworld\n");
        let _ = std::fs::remove_file(&out);
        assert!(file_at_commit_to_temp(&dir, hash.trim(), "missing.txt").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discard_hunk_reverts_only_selected_hunk() {
        let dir = temp_repo("discardhunk");
        let orig: String = (1..=20).map(|i| format!("line{i}\n")).collect();
        std::fs::write(dir.join("c.txt"), &orig).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "add c"]).unwrap();
        let edited = orig.replace("line2\n", "LINE2\n").replace("line18\n", "LINE18\n");
        std::fs::write(dir.join("c.txt"), &edited).unwrap();
        let diff = run_git(Some(&dir), &["diff", "--no-color", "--", "c.txt"]).unwrap();
        let (_, hunks) = split_diff_hunks(&diff);
        assert_eq!(hunks.len(), 2);
        let first = hunks[0].lines().next().unwrap().trim_end_matches('\r').to_string();
        discard_hunk_in(&dir, "c.txt", &first, false, None).unwrap();
        let now = std::fs::read_to_string(dir.join("c.txt")).unwrap();
        assert!(now.contains("line2\n") && !now.contains("LINE2"), "第一区块应被放弃：{now}");
        assert!(now.contains("LINE18\n"), "第二区块应保留：{now}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage_and_unstage_hunk_touch_only_that_hunk() {
        let dir = temp_repo("stagehunk");
        let orig: String = (1..=20).map(|i| format!("line{i}\n")).collect();
        std::fs::write(dir.join("c.txt"), &orig).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "add c"]).unwrap();
        let edited = orig.replace("line2\n", "LINE2\n").replace("line18\n", "LINE18\n");
        std::fs::write(dir.join("c.txt"), &edited).unwrap();
        let diff = run_git(Some(&dir), &["diff", "--no-color", "--", "c.txt"]).unwrap();
        let (_, hunks) = split_diff_hunks(&diff);
        let first = hunks[0].lines().next().unwrap().trim_end_matches('\r').to_string();
        stage_hunk_in(&dir, "c.txt", &first, None).unwrap();
        let cached = run_git(Some(&dir), &["diff", "--cached", "--no-color", "--", "c.txt"]).unwrap();
        assert!(cached.contains("+LINE2") && !cached.contains("LINE18"), "只应暂存第一区块：{cached}");
        let work = run_git(Some(&dir), &["diff", "--no-color", "--", "c.txt"]).unwrap();
        assert!(work.contains("+LINE18") && !work.contains("LINE2"), "第二区块留在工作区：{work}");
        unstage_hunk_in(&dir, "c.txt", &first, None).unwrap();
        let cached = run_git(Some(&dir), &["diff", "--cached", "--no-color", "--", "c.txt"]).unwrap();
        assert!(cached.trim().is_empty(), "取消暂存后不应有已暂存改动：{cached}");
        let now = std::fs::read_to_string(dir.join("c.txt")).unwrap();
        assert!(now.contains("LINE2\n") && now.contains("LINE18\n"), "工作区改动应保留：{now}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn context_lines_control_hunks_and_actions_match() {
        let dir = temp_repo("ctxlines");
        let orig: String = (1..=20).map(|i| format!("line{i}\n")).collect();
        std::fs::write(dir.join("c.txt"), &orig).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "add c"]).unwrap();
        let edited = orig.replace("line2\n", "LINE2\n").replace("line18\n", "LINE18\n");
        std::fs::write(dir.join("c.txt"), &edited).unwrap();
        let d1 = run_git(Some(&dir), &["diff", "--no-color", "--unified=1", "--", "c.txt"]).unwrap();
        let (_, hunks1) = split_diff_hunks(&d1);
        assert_eq!(hunks1.len(), 2, "上下文 1 应显示两个区块：{d1}");
        let d12 = run_git(Some(&dir), &["diff", "--no-color", "--unified=12", "--", "c.txt"]).unwrap();
        assert_eq!(split_diff_hunks(&d12).1.len(), 1, "上下文 12 应合并为一个区块：{d12}");
        let flag = ctx_flag(Some(1000000));
        let full = run_git(Some(&dir), &["diff", "--no-color", flag.as_str(), "--", "c.txt"]).unwrap();
        assert_eq!(split_diff_hunks(&full).1.len(), 1, "显示全文应只有一个区块");
        assert!(full.contains(" line1\n") && full.contains(" line20\n"), "显示全文应包含整个文件上下文：{full}");
        let first = hunks1[0].lines().next().unwrap().trim_end_matches('\r').to_string();
        stage_hunk_in(&dir, "c.txt", &first, Some(1)).unwrap();
        let cached = run_git(Some(&dir), &["diff", "--cached", "--no-color", "--", "c.txt"]).unwrap();
        assert!(cached.contains("+LINE2") && !cached.contains("LINE18"), "上下文 1 的区块头应能匹配暂存：{cached}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compare_versions_resolves_each_mode() {
        let dir = temp_repo("compareversions");
        std::fs::write(dir.join("a.txt"), "hello\nv2\n").unwrap();
        run_git(Some(&dir), &["commit", "-am", "v2"]).unwrap();
        let hash = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let hash = hash.trim().to_string();
        let (old, new) = compare_versions(&dir, "commit", Some(&hash), None, "a.txt", false).unwrap();
        assert_eq!(String::from_utf8(old).unwrap(), "hello\n");
        assert_eq!(String::from_utf8(new).unwrap(), "hello\nv2\n");
        std::fs::write(dir.join("a.txt"), "hello\nv3\n").unwrap();
        let (old, new) = compare_versions(&dir, "work", None, None, "a.txt", false).unwrap();
        assert_eq!(String::from_utf8(old).unwrap(), "hello\nv2\n");
        assert_eq!(String::from_utf8(new).unwrap(), "hello\nv3\n");
        std::fs::write(dir.join("u.txt"), "untracked\n").unwrap();
        let (old, new) = compare_versions(&dir, "work", None, None, "u.txt", false).unwrap();
        assert!(old.is_empty());
        assert_eq!(String::from_utf8(new).unwrap(), "untracked\n");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        let (old, new) = compare_versions(&dir, "work", None, None, "a.txt", true).unwrap();
        assert_eq!(String::from_utf8(old).unwrap(), "hello\nv2\n");
        assert_eq!(String::from_utf8(new).unwrap(), "hello\nv3\n");
        run_git(Some(&dir), &["reset", "-q"]).unwrap();
        std::fs::write(dir.join("a.txt"), "hello\nstashed\n").unwrap();
        stash_save_in(&dir, Some("cmp"), false, false).unwrap();
        let (old, new) = compare_versions(&dir, "stash", None, Some("stash@{0}"), "a.txt", false).unwrap();
        assert_eq!(String::from_utf8(old).unwrap(), "hello\nv2\n");
        assert_eq!(String::from_utf8(new).unwrap(), "hello\nstashed\n");
        assert!(safe_rel_path("../secret").is_err());
        assert!(safe_rel_path("/abs/path").is_err());
        assert!(safe_rel_path("src/a.txt").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discard_staged_hunk_clears_index_and_worktree() {
        let dir = temp_repo("discardstagedhunk");
        let orig: String = (1..=20).map(|i| format!("line{i}\n")).collect();
        std::fs::write(dir.join("c.txt"), &orig).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "add c"]).unwrap();
        let edited = orig.replace("line2\n", "LINE2\n").replace("line18\n", "LINE18\n");
        std::fs::write(dir.join("c.txt"), &edited).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        let diff = run_git(Some(&dir), &["diff", "--cached", "--no-color", "--", "c.txt"]).unwrap();
        let (_, hunks) = split_diff_hunks(&diff);
        let first = hunks[0].lines().next().unwrap().trim_end_matches('\r').to_string();
        discard_hunk_in(&dir, "c.txt", &first, true, None).unwrap();
        let now = std::fs::read_to_string(dir.join("c.txt")).unwrap();
        assert!(now.contains("line2\n") && !now.contains("LINE2"), "第一区块应同时从工作区撤回：{now}");
        assert!(now.contains("LINE18\n"), "第二区块应保留：{now}");
        let cached = run_git(Some(&dir), &["diff", "--cached", "--no-color", "--", "c.txt"]).unwrap();
        assert!(cached.contains("+LINE18") && !cached.contains("LINE2"), "第一区块也应从暂存区撤回：{cached}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discard_file_discards_unstaged_and_staged_changes() {
        let dir = temp_repo("discardfile");
        // 暂存 a.txt 的修改后再改动工作区：未暂存放弃只丢工作区改动，已暂存放弃恢复到 HEAD
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        std::fs::write(dir.join("a.txt"), "hello\nstaged\ndirty\n").unwrap();
        discard_file_in(&dir, "a.txt", false).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\nworld\n");
        discard_file_in(&dir, "a.txt", true).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_commit_file_and_hunk_reverse_into_worktree() {
        let dir = temp_repo("rollbackcommit");
        let orig: String = (1..=20).map(|i| format!("line{i}\n")).collect();
        std::fs::write(dir.join("c.txt"), &orig).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "add c"]).unwrap();
        let edited = orig.replace("line2\n", "LINE2\n").replace("line18\n", "LINE18\n");
        std::fs::write(dir.join("c.txt"), &edited).unwrap();
        run_git(Some(&dir), &["add", "c.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "edit c"]).unwrap();
        let hash = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let hash = hash.trim().to_string();
        let diff = commit_patch(&dir, &hash, "c.txt", None).unwrap();
        let (_, hunks) = split_diff_hunks(&diff);
        assert_eq!(hunks.len(), 2);
        let first = hunks[0].lines().next().unwrap().trim_end_matches('\r').to_string();
        rollback_commit_hunk_in(&dir, &hash, "c.txt", &first, None).unwrap();
        let now = std::fs::read_to_string(dir.join("c.txt")).unwrap();
        assert!(now.contains("line2\n") && !now.contains("LINE2"), "回滚区块应还原第一区块：{now}");
        assert!(now.contains("LINE18\n"), "第二区块应保留：{now}");
        // 提交历史不应被改写
        let head = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        assert_eq!(head.trim(), hash);
        std::fs::write(dir.join("c.txt"), edited.as_str()).unwrap();
        rollback_commit_file_in(&dir, &hash, "c.txt").unwrap();
        let now = std::fs::read_to_string(dir.join("c.txt")).unwrap();
        assert_eq!(now, orig, "回滚文件应把整个提交的改动反向应用：{now}");
        // 新增该文件的提交：回滚会把工作区文件删掉
        let add_commit = run_git(Some(&dir), &["rev-parse", "HEAD~1"]).unwrap();
        std::fs::write(dir.join("c.txt"), orig.as_str()).unwrap();
        rollback_commit_file_in(&dir, add_commit.trim(), "c.txt").unwrap();
        assert!(!dir.join("c.txt").exists());
        let root = run_git(Some(&dir), &["rev-list", "--max-parents=0", "HEAD"]).unwrap();
        let root_patch = commit_patch(&dir, root.trim(), "a.txt", None).unwrap();
        assert!(root_patch.contains("+hello"), "根提交的 patch 应可读取：{root_patch}");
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

    #[test]
    fn create_branch_tag_and_patch_at_commit() {
        let dir = temp_repo("branchtag");
        let head = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let head = head.trim().to_string();
        create_branch_in(&dir, "feature/x", &head).unwrap();
        let listed = run_git(Some(&dir), &["branch", "--list", "feature/x"]).unwrap();
        assert!(listed.contains("feature/x"), "应创建分支：{listed}");
        let err = create_branch_in(&dir, "feature/x", &head).unwrap_err();
        assert!(err.contains("已存在"), "{err}");
        assert!(create_branch_in(&dir, "bad name", &head).unwrap_err().contains("不合法"));
        create_tag_in(&dir, "v1", &head, "").unwrap();
        create_tag_in(&dir, "v2", &head, "release 2").unwrap();
        let kind = run_git(Some(&dir), &["cat-file", "-t", "v2"]).unwrap();
        assert_eq!(kind.trim(), "tag", "带说明的应为附注标签");
        assert!(create_tag_in(&dir, "v1", &head, "").unwrap_err().contains("已存在"));
        let out_dir = dir.join("patches");
        std::fs::create_dir_all(&out_dir).unwrap();
        let p = create_patch_in(&dir, &head, out_dir.to_str().unwrap()).unwrap();
        assert!(p.ends_with(".patch") && std::path::Path::new(&p).exists(), "补丁应生成：{p}");
        let body = std::fs::read_to_string(&p).unwrap();
        assert!(body.contains("a.txt") && body.contains("+hello"), "补丁应包含该提交的改动：{body}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_to_commit_supports_soft_mixed_hard() {
        let dir = temp_repo("resettocommit");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let first = run_git(Some(&dir), &["rev-parse", "HEAD~1"]).unwrap();
        let first = first.trim().to_string();
        reset_to_commit_in(&dir, &first, "soft").unwrap();
        let subj = run_git(Some(&dir), &["log", "-1", "--pretty=format:%s"]).unwrap();
        assert_eq!(subj.trim(), "init: first");
        let staged = run_git(Some(&dir), &["diff", "--cached", "--name-only"]).unwrap();
        assert!(staged.contains("a.txt"), "软重置应保留改动在暂存区：{staged}");
        reset_to_commit_in(&dir, &first, "mixed").unwrap();
        let staged = run_git(Some(&dir), &["diff", "--cached", "--name-only"]).unwrap();
        assert!(staged.trim().is_empty(), "混合重置应取消暂存：{staged}");
        let work = run_git(Some(&dir), &["diff", "--name-only"]).unwrap();
        assert!(work.contains("a.txt"), "混合重置应保留工作区改动：{work}");
        reset_to_commit_in(&dir, &first, "hard").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\n", "硬重置应丢弃改动");
        assert!(reset_to_commit_in(&dir, &first, "weird").unwrap_err().contains("不支持"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn revert_and_cherry_pick_create_new_commits() {
        let dir = temp_repo("revertpick");
        run_git(Some(&dir), &["add", "a.txt"]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let second = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let second = second.trim().to_string();
        let reverted = revert_commit_in(&dir, &second).unwrap();
        assert!(!reverted.is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\n", "回滚应反向应用改动");
        let count = run_git(Some(&dir), &["rev-list", "--count", "HEAD"]).unwrap();
        assert_eq!(count.trim(), "3", "回滚应产生新提交");
        let first = run_git(Some(&dir), &["rev-parse", "HEAD~2"]).unwrap();
        run_git(Some(&dir), &["reset", "--hard", first.trim()]).unwrap();
        let picked = cherry_pick_in(&dir, &second).unwrap();
        assert!(!picked.is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\nworld\n", "遴选应引入该提交改动");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checkout_commit_detaches_head_and_lists_all_branches() {
        let dir = temp_repo("checkoutcommit");
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let first = run_git(Some(&dir), &["rev-parse", "HEAD~1"]).unwrap();
        let first = first.trim().to_string();
        let short = checkout_commit_in(&dir, &first).unwrap();
        assert!(first.starts_with(&short), "short={short} first={first}");
        assert_eq!(run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap().trim(), first);
        let cur = run_git(Some(&dir), &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
        assert_eq!(cur.trim(), "HEAD", "检出提交后应处于分离 HEAD");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\n");
        assert!(!dir.join("b.txt").exists(), "检出的提交里没有 b.txt，工作区应移除");
        assert_eq!(summarize(&dir).unwrap().branch, "分离 HEAD");
        let log = read_log(&dir, 50, "all", true, "topo").unwrap();
        assert_eq!(log.len(), 2, "分离 HEAD 时历史应显示所有分支的提交");
        assert!(log.iter().any(|c| c.hash == first));
        assert!(log.iter().any(|c| c.subject == "second"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checkout_commit_rejects_conflicting_local_changes() {
        let dir = temp_repo("checkoutdirty");
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let first = run_git(Some(&dir), &["rev-parse", "HEAD~1"]).unwrap();
        let first = first.trim().to_string();
        std::fs::write(dir.join("a.txt"), "dirty\n").unwrap();
        let err = checkout_commit_in(&dir, &first).unwrap_err();
        assert!(err.contains("工作区有未提交改动"), "{err}");
        let cur = run_git(Some(&dir), &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
        assert_eq!(cur.trim(), "main", "被拒绝后应停留在原分支");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checkout_branch_switches_and_rejects_missing() {
        let dir = temp_repo("checkoutbranch");
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let first = run_git(Some(&dir), &["rev-parse", "HEAD~1"]).unwrap();
        run_git(Some(&dir), &["branch", "old", first.trim()]).unwrap();
        checkout_branch_in(&dir, "old").unwrap();
        assert_eq!(run_git(Some(&dir), &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap().trim(), "old");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "hello\n");
        assert!(!dir.join("b.txt").exists());
        checkout_branch_in(&dir, "main").unwrap();
        assert_eq!(run_git(Some(&dir), &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap().trim(), "main");
        assert!(dir.join("b.txt").exists());
        let err = checkout_branch_in(&dir, "nope").unwrap_err();
        assert!(err.contains("不存在"), "{err}");
        let err = checkout_branch_in(&dir, "bad..name").unwrap_err();
        assert!(err.contains("不合法"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_log_filters_scope_remotes_and_branch() {
        let dir = temp_repo("logfilter");
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "second"]).unwrap();
        let first = run_git(Some(&dir), &["rev-parse", "HEAD~1"]).unwrap();
        let first = first.trim().to_string();
        run_git(Some(&dir), &["branch", "old", &first]).unwrap();
        // 造一个只在远端引用上的提交
        run_git(Some(&dir), &["checkout", "--detach", "HEAD"]).unwrap();
        std::fs::write(dir.join("c.txt"), "remote\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "remote-only"]).unwrap();
        let remote = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        run_git(Some(&dir), &["update-ref", "refs/remotes/origin/main", remote.trim()]).unwrap();
        run_git(Some(&dir), &["checkout", "main"]).unwrap();

        let subs = |v: Vec<CommitInfo>| v.into_iter().map(|c| c.subject).collect::<Vec<_>>();
        let all = subs(read_log(&dir, 50, "all", true, "topo").unwrap());
        assert!(all.contains(&"remote-only".to_string()), "显示远程分支时应包含远端独有提交：{all:?}");
        assert!(all.contains(&"second".to_string()));
        let hidden = subs(read_log(&dir, 50, "all", false, "topo").unwrap());
        assert!(!hidden.contains(&"remote-only".to_string()), "隐藏远程分支时不应出现远端独有提交：{hidden:?}");
        assert!(hidden.contains(&"second".to_string()));
        let cur = subs(read_log(&dir, 50, "current", true, "topo").unwrap());
        assert!(!cur.contains(&"remote-only".to_string()));
        assert!(cur.contains(&"second".to_string()));
        let old = subs(read_log(&dir, 50, "old", true, "topo").unwrap());
        assert!(old.contains(&"init: first".to_string()));
        assert!(!old.contains(&"second".to_string()), "指定分支只应显示该分支历史：{old:?}");
        let old2 = subs(read_log(&dir, 50, "branch:old", true, "topo").unwrap());
        assert!(old2.contains(&"init: first".to_string()));
        assert!(!old2.contains(&"second".to_string()), "branch: 前缀的范围也应只显示该分支历史：{old2:?}");
        let dated = read_log(&dir, 50, "all", true, "date").unwrap();
        assert_eq!(dated.len(), 3);
        let page1 = read_log(&dir, 2, "all", true, "topo").unwrap();
        assert_eq!(page1.len(), 2);
        let page2 = read_log_from(&dir, 2, 50, "all", true, "topo").unwrap().commits;
        assert_eq!(page2.len(), 1, "skip 应跳过第一页");
        assert_eq!(page2[0].subject, "init: first", "第二页应是剩余的最旧提交");
        assert!(!page1.iter().any(|c| c.hash == page2[0].hash));
        assert!(read_log(&dir, 50, "nope", true, "topo").err().unwrap().contains("不存在"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_log_filters_by_file_and_remote_scope() {
        let dir = temp_repo("logfilefilter");
        std::fs::write(dir.join("only-a.txt"), "a\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "touch only-a"]).unwrap();
        std::fs::write(dir.join("only-b.txt"), "b\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "touch only-b"]).unwrap();
        let log_deco = Arc::new(Mutex::new(None));
        let page = read_log_filtered(&dir, 0, 50, "all", true, "topo", Some("only-a.txt"), None, &log_deco).unwrap();
        assert_eq!(page.commits.len(), 1, "文件过滤只返回改动过该文件的提交");
        assert_eq!(page.commits[0].subject, "touch only-a");
        assert!(!page.cur_line_exists);
        let remote = read_log_filtered(&dir, 0, 50, "all", true, "topo", None, None, &log_deco).unwrap();
        let full_hash = remote.commits[0].hash.clone();
        run_git(Some(&dir), &["update-ref", "refs/remotes/origin/feat", &full_hash]).unwrap();
        let rp = read_log_filtered(&dir, 0, 50, "remote:origin/feat", true, "topo", None, None, &log_deco).unwrap();
        assert_eq!(rp.commits.len(), 3);
        assert!(read_log_filtered(&dir, 0, 50, "remote:origin/nope", true, "topo", None, None, &log_deco).is_err());
        assert!(read_log_filtered(&dir, 0, 50, "all", true, "topo", Some(":bad"), None, &log_deco).is_err());
        let hs: Vec<String> = remote.commits.iter().take(2).map(|c| c.hash.clone()).collect();
        let set_p = read_log_filtered(&dir, 0, 50, "all", true, "topo", None, Some(&hs), &log_deco).unwrap();
        assert_eq!(set_p.commits.len(), 2, "指定哈希集合时只返回这几个提交");
        let short_a = &hs[1][..7];
        let short_b = &hs[0][..7];
        let sentence = format!("把 {} 合并进来，另外 cherry-pick {}（顺便忽略 2026 和 {}）", short_a, short_b, short_a);
        let mentioned = resolve_mentioned_commits(&dir, &sentence);
        assert_eq!(mentioned.len(), 2, "一句话里的多个短提交号应全部解析且去重");
        assert_eq!(mentioned[0].hash, hs[1], "结果顺序应按文字提及顺序");
        assert_eq!(mentioned[1].hash, hs[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_repo_in_finds_subject_author_and_files() {
        let dir = temp_repo("searchrepo");
        std::fs::write(dir.join("menu.rs"), "fn m() {}\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "操作优化，待提交和已提交文件右键操作"]).unwrap();
        std::fs::write(dir.join("menu.rs"), "fn m2() {}\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "提交历史筛选分页与提交右键操作"]).unwrap();

        let r = search_repo_in(&dir, "右键操作");
        assert_eq!(r.commits.len(), 2, "中文关键词应命中提交说明");
        assert_eq!(r.commit_total, 2);

        for i in 0..12 {
            run_git(Some(&dir), &["commit", "--allow-empty", "-m", &format!("extra {i}")]).unwrap();
        }
        let by_author = search_repo_in(&dir, "Tester");
        assert_eq!(by_author.commits.len(), 10, "下拉预览最多 10 条");
        assert_eq!(by_author.commit_total, 15, "总数应是全部匹配提交");
        let all = search_commit_hashes(&dir, "Tester");
        assert_eq!(all.len(), 15, "列表中显示应能拿到全部匹配提交");
        let state = AppState::new();
        let page = read_log_filtered(&dir, 0, 50, "all", true, "date", None, Some(&all), &state.log_deco).unwrap();
        assert_eq!(page.commits.len(), 15, "hashes 筛选应完整返回所有提交");
        assert!(page.commits.iter().all(|c| all.contains(&c.hash)));

        let by_file = search_repo_in(&dir, "menu.rs");
        assert!(by_file.files.iter().any(|f| f == "menu.rs"));

        assert!(search_repo_in(&dir, "绝不存在的词zzz").commits.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_log_marks_current_branch_line() {
        let dir = temp_repo("curline");
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        // 同秒提交会让 topo-order 的先后不稳定，用固定时间戳保证 main 一定比 feat 新
        let commit_at = |msg: &str, ts: &str| {
            let mut cmd = git_command();
            cmd.arg("-C").arg(&dir)
                .env("GIT_AUTHOR_DATE", ts)
                .env("GIT_COMMITTER_DATE", ts)
                .args(["commit", "-m", msg]);
            assert!(cmd.output().map(|o| o.status.success()).unwrap_or(false), "commit 失败");
        };
        // 从 first 分出 feat 并提交 X
        let first = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        run_git(Some(&dir), &["branch", "feat", first.trim()]).unwrap();
        checkout_branch_in(&dir, "feat").unwrap();
        std::fs::write(dir.join("f.txt"), "feat\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        commit_at("feat-x", "2024-01-01T00:00:00Z");
        // 回 main 再提交（时间更新），让 main 成为最新线
        checkout_branch_in(&dir, "main").unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        commit_at("second", "2024-01-02T00:00:00Z");
        checkout_branch_in(&dir, "feat").unwrap();

        let page = read_log_from(&dir, 0, 50, "all", true, "topo").unwrap();
        assert!(page.cur_line_exists, "当前分支有自己的线时 exists 应为 true");
        let by_subject = |s: &str| page.commits.iter().find(|c| c.subject == s).unwrap();
        assert!(by_subject("feat-x").cur_line, "feat-x 应在当前分支线上");
        assert!(!by_subject("second").cur_line);
        assert!(!by_subject("init: first").cur_line);
        // 第一页看不到 feat-x，但 exists 必须仍为 true（泳道前缀稳定依赖它）
        let p1 = read_log_from(&dir, 0, 1, "all", true, "topo").unwrap();
        assert_eq!(p1.commits.len(), 1);
        assert!(p1.cur_line_exists);
        assert!(!p1.commits[0].cur_line);
        // 当前分支范围下没有侧线
        let cur = read_log_from(&dir, 0, 50, "current", true, "topo").unwrap();
        assert!(!cur.cur_line_exists);
        // HEAD 回到 main 后不再有当前分支侧线
        checkout_branch_in(&dir, "main").unwrap();
        let all2 = read_log_from(&dir, 0, 50, "all", true, "topo").unwrap();
        assert!(!all2.cur_line_exists);
        assert!(all2.commits.iter().all(|c| !c.cur_line));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 造一个 main 与 feat 已分叉且 feat 有独立提交的仓库
    fn merge_fixture(label: &str) -> PathBuf {
        let dir = temp_repo(label);
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        run_git(Some(&dir), &["checkout", "-b", "feat"]).unwrap();
        std::fs::write(dir.join("f.txt"), "feat\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "feat x"]).unwrap();
        checkout_branch_in(&dir, "main").unwrap();
        dir
    }

    #[test]
    fn merge_branch_fast_forwards_and_reports_up_to_date() {
        let dir = merge_fixture("merge-ff");
        let r = merge_branch_in(&dir, "feat", false, false, false, false);
        assert!(r.ok, "实际：{r:?}");
        assert!(r.message.contains("feat"));
        assert!(dir.join("f.txt").exists(), "快进合并应带来 feat 的文件");
        let again = merge_branch_in(&dir, "feat", false, false, false, false);
        assert!(again.ok && again.message.contains("已经是最新"), "实际：{again:?}");
        let empty = merge_branch_in(&dir, "  ", false, false, false, false);
        assert_eq!(empty.code, "other");
        let missing = merge_branch_in(&dir, "does-not-exist", false, false, false, false);
        assert_eq!(missing.code, "not_found", "实际：{missing:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_branch_no_ff_creates_merge_commit_and_squash_stages_only() {
        let dir = merge_fixture("merge-noff");
        let r = merge_branch_in(&dir, "feat", true, false, false, false);
        assert!(r.ok, "实际：{r:?}");
        let parents = run_git(Some(&dir), &["rev-list", "--parents", "-n", "1", "HEAD"]).unwrap();
        assert_eq!(parents.split_whitespace().count(), 3, "--no-ff 应生成双父合并提交：{parents}");
        let _ = std::fs::remove_dir_all(&dir);

        let dir = merge_fixture("merge-squash");
        let head_before = run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap();
        let r = merge_branch_in(&dir, "feat", false, true, false, false);
        assert!(r.ok && r.message.contains("需手动提交"), "实际：{r:?}");
        assert_eq!(run_git(Some(&dir), &["rev-parse", "HEAD"]).unwrap(), head_before, "--squash 不应移动 HEAD");
        let staged = run_git(Some(&dir), &["diff", "--cached", "--name-only"]).unwrap();
        assert!(staged.contains("f.txt"), "压缩合并应把改动放进暂存区：{staged}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_branch_conflict_dirty_and_detached() {
        let dir = merge_fixture("merge-conflict");
        std::fs::write(dir.join("f.txt"), "main side\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "main side"]).unwrap();
        let r = merge_branch_in(&dir, "feat", false, false, false, false);
        assert_eq!(r.code, "conflict", "实际：{r:?}");
        assert!(is_merging(&dir), "冲突后应留下 MERGE_HEAD");
        assert!(r.message.contains("继续合并"));
        run_git(Some(&dir), &["merge", "--abort"]).unwrap();
        // 未提交改动与待合并分支冲突时应报 dirty
        std::fs::write(dir.join("f.txt"), "dirty worktree\n").unwrap();
        let r2 = merge_branch_in(&dir, "feat", false, false, false, false);
        assert_eq!(r2.code, "dirty", "实际：{r2:?}");
        run_git(Some(&dir), &["checkout", "--", "f.txt"]).unwrap();
        run_git(Some(&dir), &["checkout", "--detach"]).unwrap();
        let r3 = merge_branch_in(&dir, "feat", false, false, false, false);
        assert_eq!(r3.code, "detached", "实际：{r3:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_log_lists_merged_commits_in_message() {
        let dir = merge_fixture("merge-log");
        checkout_branch_in(&dir, "feat").unwrap();
        std::fs::write(dir.join("g.txt"), "more\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "feat y"]).unwrap();
        checkout_branch_in(&dir, "main").unwrap();
        std::fs::write(dir.join("m.txt"), "main\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "main y"]).unwrap();
        let r = merge_branch_in(&dir, "feat", true, false, false, true);
        assert!(r.ok, "实际：{r:?}");
        let msg = run_git(Some(&dir), &["log", "-1", "--pretty=%B"]).unwrap();
        assert!(msg.contains("feat y"), "--log 应把被合并提交写进合并说明：{msg}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rebase_onto_rewrites_branch_and_classifies_conflict() {
        let dir = merge_fixture("rebase-ok");
        std::fs::write(dir.join("m.txt"), "main\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "main y"]).unwrap();
        checkout_branch_in(&dir, "feat").unwrap();
        let before = run_git(Some(&dir), &["rev-parse", "feat"]).unwrap();
        let r = rebase_onto_in(&dir, "main");
        assert!(r.ok, "实际：{r:?}");
        assert_ne!(run_git(Some(&dir), &["rev-parse", "feat"]).unwrap(), before, "变基应重写 feat 的提交");
        let log = run_git(Some(&dir), &["log", "--oneline", "-3"]).unwrap();
        assert!(log.contains("feat x") && log.contains("main y"), "实际：{log}");
        let again = rebase_onto_in(&dir, "main");
        assert!(again.ok && again.message.contains("无需变基"), "实际：{again:?}");
        let _ = std::fs::remove_dir_all(&dir);

        let dir = merge_fixture("rebase-conflict");
        std::fs::write(dir.join("f.txt"), "main side\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "main side"]).unwrap();
        checkout_branch_in(&dir, "feat").unwrap();
        let r = rebase_onto_in(&dir, "main");
        assert_eq!(r.code, "conflict", "实际：{r:?}");
        assert!(is_rebasing(&dir), "冲突后应留下变基状态");
        assert!(r.message.contains("继续变基"));
        run_git(Some(&dir), &["rebase", "--abort"]).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn local_ref(name: &str) -> Vec<BranchRef> {
        vec![BranchRef { name: name.to_string(), kind: "local".to_string() }]
    }

    #[test]
    fn delete_branches_local_merged_unmerged_and_current() {
        let dir = temp_repo("delbranch");
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        run_git(Some(&dir), &["clean", "-qfd"]).unwrap();
        run_git(Some(&dir), &["branch", "merged", "HEAD"]).unwrap();
        run_git(Some(&dir), &["checkout", "-qb", "unmerged"]).unwrap();
        std::fs::write(dir.join("u.txt"), "u\n").unwrap();
        run_git(Some(&dir), &["add", "."]).unwrap();
        run_git(Some(&dir), &["commit", "-m", "unmerged work"]).unwrap();
        checkout_branch_in(&dir, "main").unwrap();

        let r = delete_branches_in(&dir, &local_ref("merged"), false);
        assert!(r.is_ok(), "实际：{r:?}");
        assert!(r.unwrap().contains("merged"));
        assert!(!run_git(Some(&dir), &["branch", "--list", "merged"]).unwrap().contains("merged"));

        let err = delete_branches_in(&dir, &local_ref("unmerged"), false).unwrap_err();
        assert!(err.message.contains("强行删除"), "{err:?}");
        assert!(run_git(Some(&dir), &["branch", "--list", "unmerged"]).unwrap().contains("unmerged"));
        assert!(delete_branches_in(&dir, &local_ref("unmerged"), true).is_ok());
        assert!(!run_git(Some(&dir), &["branch", "--list", "unmerged"]).unwrap().contains("unmerged"));

        let cur = delete_branches_in(&dir, &local_ref("main"), true).unwrap_err();
        assert!(cur.message.contains("当前所在分支"), "{cur:?}");
        assert!(delete_branches_in(&dir, &[], false).unwrap_err().message.contains("请先选择"));
        assert!(delete_branches_in(&dir, &local_ref("nope"), false).unwrap_err().message.contains("不存在"));
        let bad = delete_branches_in(&dir, &local_ref("--oops"), false).unwrap_err();
        assert!(bad.message.contains("不合法"), "{bad:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_branches_remote_pushes_delete_and_clears_tracking_ref() {
        let dir = temp_repo("delremote");
        run_git(Some(&dir), &["reset", "--hard"]).unwrap();
        run_git(Some(&dir), &["clean", "-qfd"]).unwrap();
        let bare = std::env::temp_dir().join(format!("gitdesk-test-{}-delremote.git", std::process::id()));
        let _ = std::fs::remove_dir_all(&bare);
        std::fs::create_dir_all(&bare).unwrap();
        run_git(Some(&bare), &["init", "-q", "--bare"]).unwrap();
        run_git(Some(&dir), &["remote", "add", "origin", bare.to_str().unwrap()]).unwrap();
        run_git(Some(&dir), &["push", "-q", "origin", "main"]).unwrap();
        run_git(Some(&dir), &["branch", "feat"]).unwrap();
        run_git(Some(&dir), &["push", "-q", "origin", "feat"]).unwrap();
        run_git(Some(&dir), &["fetch", "-q", "origin"]).unwrap();
        assert!(run_git(Some(&dir), &["show-ref", "--verify", "--quiet", "refs/remotes/origin/feat"]).is_ok());

        let refs = vec![BranchRef { name: "origin/feat".to_string(), kind: "remote".to_string() }];
        let r = delete_branches_in(&dir, &refs, false);
        assert!(r.is_ok(), "实际：{r:?}");
        assert!(run_git(Some(&dir), &["show-ref", "--verify", "--quiet", "refs/remotes/origin/feat"]).is_err(),
                "远端跟踪引用应同步清除");
        assert!(run_git(Some(&bare), &["branch", "--list", "feat"]).unwrap().trim().is_empty(),
                "远端服务器上的 feat 应被删除");
        let bad = delete_branches_in(&dir, &[BranchRef { name: "--oops".into(), kind: "remote".into() }], false).unwrap_err();
        assert!(bad.message.contains("不合法"), "{bad:?}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }
}