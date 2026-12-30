import { reactive } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { splitStatus, normEntry } from "./gitutil.js";
import { recentRepos, rememberRepo, removeRecent } from "./recent.js";
import { loadGroups, saveGroups, newId } from "./repogroups.js";
import { loadFolders, saveFolders } from "./repofolders.js";
import { loadExcludeText, saveExcludeText } from "./excludeRules.js";

const groupState = loadGroups();

/** Windows 使用无边框窗口，工具栏即自定义标题栏（见 tauri.windows.conf.json） */
export const IS_WINDOWS = typeof navigator !== "undefined" && /Windows|Win32|Win64/i.test(navigator.userAgent);

const DISPLAY_DEFAULTS = { icon: true, branch: true, changes: true, ahead: true, behind: true, repoEditor: false, folderEditor: false };
function readDisplay() {
  try {
    const v = JSON.parse(localStorage.getItem("gitdesk.display")) || {};
    const out = {};
    for (const k of Object.keys(DISPLAY_DEFAULTS)) out[k] = v[k] === undefined ? DISPLAY_DEFAULTS[k] : !!v[k];
    return out;
  } catch { return { ...DISPLAY_DEFAULTS }; }
}

const HISTORY_KEY = "gitdesk.historyFilter";
const HISTORY_DEFAULTS = { scope: "all", showRemotes: true, order: "date", file: null, hashes: null };
function readHistoryFilter() {
  try {
    const v = JSON.parse(localStorage.getItem(HISTORY_KEY)) || {};
    return {
      scope: typeof v.scope === "string" && v.scope ? v.scope : HISTORY_DEFAULTS.scope,
      showRemotes: v.showRemotes === undefined ? HISTORY_DEFAULTS.showRemotes : !!v.showRemotes,
      order: v.order === "topo" ? "topo" : "date",
      file: typeof v.file === "string" && v.file ? v.file : null,
      hashes: Array.isArray(v.hashes) && v.hashes.length ? v.hashes.filter((h) => typeof h === "string").slice(0, 100) : null,
    };
  } catch { return { ...HISTORY_DEFAULTS }; }
}

export const store = reactive({
  repo: null,
  // 正在切换的目标仓库路径：点击切换时立即置为乐观值，让侧栏先高亮、右侧先显示加载动画，
  // open_repo 真正返回后再清空。内网盘上切换要 1 秒左右，靠它避免「点了没反应」的卡顿感。
  pendingRepo: null,
  repos: recentRepos(),
  groups: groupState.groups,
  membership: groupState.membership,
  order: groupState.order,
  colors: groupState.colors,
  aliases: groupState.aliases,
  folded: groupState.folded,
  foldOpen: groupState.foldOpen,
  pullingRepos: {},
  folders: loadFolders(),
  folderScans: {},
  entries: [],
  commits: [],
  commitsHasMore: false,
  commitsCurLine: false,
  commitsLoading: false,
  branches: [],
  tags: [],
  stashes: [],
  selectedStash: null,
  stashFiles: [],
  stashPath: null,
  stashDiff: "",
  selectedPath: null,
  selectedStaged: false,
  diff: "",
  selectedCommit: null,
  commitFiles: [],
  commitDiff: "",
  commitPath: null,
  busy: false,
  netOp: null,
  checkingRepos: {},
  error: "",
  commitTrigger: 0,
  pendingInit: null,
  authPrompt: null,
  syncPrompt: null,
  rewritePrompt: null,
  stashPrompt: null,
  stashApplyPrompt: null,
  branchPrompt: null,
  mergePrompt: null,
  badges: {},
  display: readDisplay(),
  historyFilter: readHistoryFilter(),
  excludeRulesText: loadExcludeText(),
  excludePrompt: false,
});

export function setExcludeRulesText(text) {
  store.excludeRulesText = String(text || "");
  saveExcludeText(store.excludeRulesText);
}

function saveHistoryFilter() {
  try { localStorage.setItem(HISTORY_KEY, JSON.stringify(store.historyFilter)); } catch { /* ignore */ }
}

function scopeForRepo() {
  let s = store.historyFilter.scope;
  if (s === "current") s = "head";
  if (s.startsWith("branch:")) {
    const name = s.slice(7);
    if (!store.branches.some((b) => b.kind === "local" && b.name === name)) s = "all";
  } else if (s.startsWith("remote:")) {
    const name = s.slice(7);
    if (!store.branches.some((b) => b.kind === "remote" && b.name === name)) s = "all";
  }
  if (s !== store.historyFilter.scope) {
    store.historyFilter.scope = s;
    saveHistoryFilter();
  }
  return s;
}

export async function setHistoryFilter(patch) {
  store.historyFilter = { ...store.historyFilter, ...patch };
  saveHistoryFilter();
  await refreshLog();
}

const LOG_PAGE = 200; // 滚动翻页每次加载的条数
const FIRST_PAGE = 50; // 首屏/切换仓库首次加载的条数，内网盘上首屏更快
let logGen = 0;

async function fetchLogPage(skip, limit = LOG_PAGE) {
  const page = await invoke("repo_log", {
    limit,
    skip,
    scope: scopeForRepo(),
    showRemotes: store.historyFilter.showRemotes,
    order: store.historyFilter.order,
    file: store.historyFilter.file || null,
    hashes: store.historyFilter.hashes || null,
  });
  // 返回条数达到请求上限，说明大概率还有更多历史；用当次 limit 判断，首屏 50 / 翻页 200 都能正确处理。
  return { ...page, hasMore: page.commits.length >= limit };
}

/** 「根据日志合并」弹窗独立取一页提交，不影响主界面的历史筛选 */
export function fetchMergeLog(scope, showRemotes, order) {
  return invoke("repo_log", {
    limit: LOG_PAGE,
    skip: 0,
    scope,
    showRemotes: !!showRemotes,
    order: order === "date" ? "date" : "topo",
    file: null,
    hashes: null,
  });
}

export async function refreshLog() {
  if (!store.repo) return;
  const gen = ++logGen;
  store.commitsLoading = false;
  try {
    const page = await fetchLogPage(0, FIRST_PAGE);
    if (gen !== logGen) return;
    store.commits = page.commits;
    store.commitsHasMore = page.hasMore;
    store.commitsCurLine = (store.historyFilter.file || store.historyFilter.hashes) ? false : page.curLineExists;
  } catch (e) { if (gen === logGen) fail(e); }
}

export async function loadMoreCommits() {
  if (!store.repo || store.commitsLoading || !store.commitsHasMore) return;
  const gen = logGen;
  store.commitsLoading = true;
  try {
    const page = await fetchLogPage(store.commits.length, LOG_PAGE);
    if (gen !== logGen) return;
    store.commits = [...store.commits, ...page.commits];
    store.commitsHasMore = page.hasMore;
    store.commitsCurLine = (store.historyFilter.file || store.historyFilter.hashes) ? false : page.curLineExists;
  } catch (e) { if (gen === logGen) fail(e); }
  finally { if (gen === logGen) store.commitsLoading = false; }
}

export async function showCommits(hashes) {
  if (!store.repo || !hashes || !hashes.length) return;
  await setHistoryFilter({ hashes: [...new Set(hashes)].slice(0, 100), file: null });
  clearCommit();
}

export async function revealCommit(hash) {
  if (!store.repo || !hash) return false;
  const gen = ++logGen;
  store.commitsLoading = true;
  try {
    store.historyFilter = { ...store.historyFilter, file: null, hashes: null, scope: "all", showRemotes: true };
    saveHistoryFilter();
    const first = await fetchLogPage(0, LOG_PAGE);
    if (gen !== logGen) return false;
    let commits = first.commits.slice();
    store.commitsCurLine = first.curLineExists;
    let hasMore = first.hasMore;
    let guard = 0;
    while (!commits.some((c) => c.hash === hash) && hasMore && guard < 25) {
      const page = await fetchLogPage(commits.length, LOG_PAGE);
      if (gen !== logGen) return false;
      commits = commits.concat(page.commits);
      hasMore = page.hasMore;
      guard++;
    }
    store.commits = commits;
    store.commitsHasMore = hasMore;
    store.selectedCommit = null;
    await selectCommit(hash);
    return true;
  } catch (e) {
    if (gen === logGen) fail(e);
    return false;
  } finally {
    if (gen === logGen) store.commitsLoading = false;
  }
}

export function toggleDisplay(key) {
  if (!(key in DISPLAY_DEFAULTS)) return;
  store.display[key] = !store.display[key];
  localStorage.setItem("gitdesk.display", JSON.stringify(store.display));
}

let badgeTimer = null;
let badgeBusy = false;
let badgeAgain = false;

export function scheduleBadges() {
  clearTimeout(badgeTimer);
  badgeTimer = setTimeout(() => { refreshBadges(); }, 150);
}

export async function refreshBadges() {
  const paths = badgePaths();
  if (!paths.length) { store.badges = {}; return; }
  if (badgeBusy) { badgeAgain = true; return; }
  badgeBusy = true;
  try {
    const list = await invoke("repo_badges", { paths });
    const map = {};
    for (const b of list) map[b.path] = b;
    store.badges = map;
  } catch { /* 徽标读取失败不影响主界面 */ }
  finally {
    badgeBusy = false;
    if (badgeAgain) { badgeAgain = false; refreshBadges(); }
  }
}

export const stagedFiles = () => splitStatus(store.entries).staged;
export const unstagedFiles = () => splitStatus(store.entries).unstaged;
export const untrackedFiles = () => splitStatus(store.entries).untracked;

function fail(e) {
  store.error = typeof e === "string" ? e : (e && e.message) || String(e);
}

let openGen = 0;
const repoCache = new Map();
const REPO_CACHE_LIMIT = 12;

function cacheRepo(path, data) {
  const key = normPath(path);
  repoCache.delete(key);
  repoCache.set(key, data);
  while (repoCache.size > REPO_CACHE_LIMIT) repoCache.delete(repoCache.keys().next().value);
}

function applyCachedRepo(path) {
  const cached = repoCache.get(normPath(path));
  if (!cached) return false;
  store.entries = cached.entries;
  store.commits = cached.commits;
  store.commitsHasMore = cached.commitsHasMore;
  store.commitsCurLine = cached.commitsCurLine;
  store.branches = cached.branches;
  store.tags = cached.tags;
  store.stashes = cached.stashes;
  return true;
}

export async function openRepo(path) {
  const gen = ++openGen;
  let ok = false;
  try {
    store.busy = true;
    store.pendingRepo = path;
    const opened = await invoke("open_repo", { path });
    // 快速连点不同仓库时，只接受最后一次切换，避免旧请求覆盖新仓库。
    if (gen !== openGen) return false;
    const summary = opened.repo;
    store.repo = summary;
    rememberRepo(summary);
    store.repos = recentRepos();
    scheduleBadges();
    localStorage.setItem("gitdesk.lastRepo", store.repo.path);
    store.selectedPath = null;
    store.selectedStaged = false;
    store.diff = "";
    store.entries = [];
    store.commits = [];
    store.commitsHasMore = false;
    store.commitsCurLine = false;
    store.commitsLoading = false;
    store.branches = [];
    store.tags = [];
    store.stashes = [];
    clearCommit();
    clearStash();
    // 最近打开过的仓库先展示会话内缓存，再把最新状态静默刷新到界面。
    const hadCache = applyCachedRepo(summary.path);
    if (hadCache) {
      // 有缓存则内容已立即可见，立刻撤遮罩。
      store.pendingRepo = null;
    }
    // 无缓存时遮罩先留着，等 refreshAll 里首屏日志真正落地后再撤，避免先闪一块空白。
    // open_repo 已同时返回摘要和状态，避免再执行一次耗时的 git status。
    await refreshAll({ refreshRepo: false, initialEntries: opened.entries, clearPending: !hadCache });
    if (gen !== openGen) return false;
    ok = true;
    return true;
  } catch (e) { if (gen === openGen) fail(e); return false; } finally {
    if (gen === openGen) {
      store.busy = false;
      store.pendingRepo = null;
      if (ok && store.repo) scheduleAutoFetch(store.repo.path);
      else if (!ok) clearTimeout(autoFetchTimer);
    }
  }
}

const AUTO_FETCH_MS = 10 * 60 * 1000;
const AUTO_FETCH_DELAY = 10000;
const AUTO_FETCH_KEY = "gitdesk.autoFetchAt";
const autoFetching = new Set();
let autoFetchTimer = null;

function readFetchAt() {
  try {
    const raw = JSON.parse(localStorage.getItem(AUTO_FETCH_KEY)) || {};
    const now = Date.now();
    const out = new Map();
    for (const k of Object.keys(raw)) {
      if (typeof raw[k] === "number" && now - raw[k] < AUTO_FETCH_MS) out.set(k, raw[k]);
    }
    return out;
  } catch { return new Map(); }
}

const autoFetchAt = readFetchAt();

function saveFetchAt() {
  const now = Date.now();
  const obj = {};
  for (const [k, t] of autoFetchAt) {
    if (now - t < AUTO_FETCH_MS) obj[k] = t;
    else autoFetchAt.delete(k);
  }
  try { localStorage.setItem(AUTO_FETCH_KEY, JSON.stringify(obj)); } catch { /* 存储不可用时忽略 */ }
}

function scheduleAutoFetch(path) {
  clearTimeout(autoFetchTimer);
  const key = normPath(path);
  autoFetchTimer = setTimeout(() => {
    autoFetchTimer = null;
    if (!store.repo || normPath(store.repo.path) !== key) return;
    autoFetchRemote(path);
  }, AUTO_FETCH_DELAY);
}

async function autoFetchRemote(path) {
  const key = normPath(path);
  if (autoFetching.has(key)) return;
  if (Date.now() - (autoFetchAt.get(key) || 0) < AUTO_FETCH_MS) return;
  autoFetchAt.set(key, Date.now());
  saveFetchAt();
  autoFetching.add(key);
  store.checkingRepos[key] = true;
  try {
    await invoke("fetch_repo", { path });
  } catch { /* 后台自动检查失败时静默，不弹登录框也不打断操作 */ }
  finally {
    delete store.checkingRepos[key];
    autoFetching.delete(key);
    if (store.repo && normPath(store.repo.path) === key) await refreshSummary();
    else scheduleBadges();
  }
}

export function isRepoChecking(path) {
  return !!(path && store.checkingRepos[normPath(path)]);
}

export function badgePaths() {
  const seen = new Set(store.repos.map((r) => r.path));
  for (const id of Object.keys(store.folderScans)) {
    for (const c of store.folderScans[id] || []) seen.add(c.path);
  }
  return [...seen];
}

export async function addRepoPaths(paths, groupId = null) {
  let firstNonRepo = null;
  for (const p of paths) {
    try {
      const ok = await invoke("check_repo", { path: p });
      if (ok) {
        if (groupId) moveRepo(p, groupId, null);
        await openRepo(p);
        continue;
      }
      const nested = await invoke("scan_repos", { root: p });
      if (nested && nested.length) addFolderProject(p);
      else if (!firstNonRepo) firstNonRepo = p;
    } catch (e) { fail(e); }
  }
  if (firstNonRepo) store.pendingInit = firstNonRepo;
}

export const EDITOR_PRESETS = [
  { id: "vscode", label: "VS Code" },
  { id: "vscode-insiders", label: "VS Code Insiders" },
  { id: "cursor", label: "Cursor" },
  { id: "trae", label: "Trae" },
  { id: "windsurf", label: "Windsurf" },
  { id: "zed", label: "Zed" },
  { id: "sublime", label: "Sublime Text" },
  { id: "webstorm", label: "WebStorm" },
  { id: "custom", label: "自定义…" },
];

export function currentEditor() {
  let prefs = {};
  try { prefs = JSON.parse(localStorage.getItem("gitdesk.prefs")) || {}; } catch {}
  const id = prefs.editor || "vscode";
  if (id === "custom") {
    const cmd = (prefs.editorCustom || "").trim();
    if (!cmd) return { id: "vscode", label: "VS Code", cmd: "" };
    const m = cmd.match(/^"([^"]+)"|^'([^']+)'|^\S+/);
    const raw = (m && (m[1] || m[2] || m[0])) || cmd;
    const name = raw.split(/[\\/]/).pop().replace(/\.(exe|app)$/i, "") || "自定义编辑器";
    return { id: "custom", label: name, cmd };
  }
  const p = EDITOR_PRESETS.find((x) => x.id === id) || EDITOR_PRESETS[0];
  return { id: p.id, label: p.label, cmd: "" };
}

export async function openIn(kind, path, extra) {
  try { await invoke("open_in", { kind, path, ...(extra || {}) }); } catch (e) { fail(e); }
}

export async function openInEditor(path) {
  const ed = currentEditor();
  await openIn("editor", path, { editorId: ed.id, editorCmd: ed.cmd });
}

export async function openRemoteServer(path) {
  try {
    const url = await invoke("remote_web_url", { path });
    await openUrl(url);
  } catch (e) { fail(e); }
}

export async function refreshSummary(expectedPath = null) {
  try {
    const summary = await invoke("current_repo");
    if (expectedPath && !sameRepoPath(store.repo && store.repo.path, expectedPath)) return;
    if (summary) {
      rememberRepo(summary);
      store.repos = recentRepos();
    }
    store.repo = summary;
  } catch (e) { fail(e); }
  scheduleBadges();
}

export async function refreshStatus() {
  try {
    const entries = (await invoke("repo_status")).map(normEntry);
    store.entries = entries;
    if (store.repo) {
      const cached = repoCache.get(normPath(store.repo.path));
      if (cached) cached.entries = entries;
    }
  } catch (e) { fail(e); }
}

let refreshGen = 0;

export async function refreshAll({ refreshRepo = true, initialEntries = null, clearPending = false } = {}) {
  if (!store.repo) return;
  const gen = ++refreshGen;
  const repoPath = store.repo.path;
  const isCurrent = () => gen === refreshGen && sameRepoPath(store.repo && store.repo.path, repoPath);
  try {
    logGen++;
    // 这些读取互不依赖，后端均在阻塞线程池中执行；Windows/内网盘上可真正并行。
    const track = (promise) => promise.then((value) => ({ value }), (error) => ({ error }));
    const branchesTask = track(invoke("branches"));
    const entriesTask = initialEntries ? Promise.resolve({ value: initialEntries }) : track(invoke("repo_status"));
    const tagsTask = track(invoke("tags"));
    const stashesTask = track(invoke("stashes"));
    const branchesResult = await branchesTask;
    if (branchesResult.error) throw branchesResult.error;
    if (!isCurrent()) return;
    store.branches = branchesResult.value;
    // 分支列表就绪后再校验历史筛选范围，避免沿用上一个仓库的分支状态；
    // 状态、标签和贮藏继续在后台并行读取，不阻塞历史开始加载。
    const pageTask = track(fetchLogPage(0, FIRST_PAGE));
    const [entriesResult, pageResult, tagsResult, stashesResult] = await Promise.all([
      entriesTask,
      pageTask,
      tagsTask,
      stashesTask,
    ]);
    for (const result of [entriesResult, pageResult, tagsResult, stashesResult]) {
      if (result.error) throw result.error;
    }
    if (!isCurrent()) return;
    const entries = (entriesResult.value || []).map(normEntry);
    const page = pageResult.value;
    const tags = tagsResult.value;
    const stashes = stashesResult.value;
    store.entries = entries;
    store.commits = page.commits;
    store.commitsHasMore = page.hasMore;
    store.commitsCurLine = page.curLineExists;
    store.commitsLoading = false;
    store.tags = tags;
    store.stashes = stashes;
    // 无缓存首次打开时，首屏日志已落地，此刻撤掉加载遮罩。
    if (clearPending) store.pendingRepo = null;
    cacheRepo(repoPath, {
      entries,
      commits: store.commits,
      commitsHasMore: store.commitsHasMore,
      commitsCurLine: store.commitsCurLine,
      branches: store.branches,
      tags,
      stashes,
    });
    // 外部工具改动后仍保持当前选中的贮藏；记录已消失（被 pop/drop）时回到工作区状态
    if (store.selectedStash) {
      if (!stashes.some((s) => s.reflog === store.selectedStash)) clearStash();
      else {
        try {
          const files = await invoke("stash_files", { reflog: store.selectedStash });
          if (!isCurrent()) return;
          store.stashFiles = files;
          if (store.stashPath && !store.stashFiles.some((f) => f.path === store.stashPath)) {
            store.stashPath = null;
            store.stashDiff = "";
          }
          if (store.stashPath) await selectStashFile(store.stashPath);
        } catch { /* 单次刷新失败不影响其余状态 */ }
      }
    }
    if (refreshRepo) await refreshSummary(repoPath);
  } catch (e) { if (isCurrent()) fail(e); }
}

let externalCheckRunning = false;

// 窗口重新聚焦时检查仓库是否被外部工具（SourceTree、终端等）改动过：
// 指纹不变就什么都不做，避免重载已加载的历史分页；变化时才整体刷新。
export async function refreshIfChanged() {
  if (!store.repo || store.busy || store.netOp || externalCheckRunning) return;
  if (store.syncPrompt || store.rewritePrompt || store.authPrompt || store.pendingInit || store.stashPrompt || store.stashApplyPrompt || store.branchPrompt || store.mergePrompt) return;
  externalCheckRunning = true;
  try {
    const sum = await invoke("current_repo");
    if (!sum || !sameRepoPath(store.repo && store.repo.path, sum.path)) return;
    if (store.busy || store.netOp) return;
    if (sum.rev === store.repo.rev) return;
    await refreshAll();
  } catch { /* 忽略：下次聚焦再检查 */ }
  finally { externalCheckRunning = false; }
}

export async function selectFile(path, staged) {
  clearStash();
  store.selectedPath = path;
  store.selectedStaged = staged;
  try {
    store.diff = await invoke("file_diff", { path, staged });
  } catch (e) { fail(e); store.diff = ""; }
}

export function clearCommit() {
  store.selectedCommit = null;
  store.commitFiles = [];
  store.commitDiff = "";
  store.commitPath = null;
}

export function clearStash() {
  store.selectedStash = null;
  store.stashFiles = [];
  store.stashPath = null;
  store.stashDiff = "";
}

function clearCurrentRepo() {
  store.repo = null;
  store.entries = [];
  store.commits = [];
  store.branches = [];
  store.tags = [];
  store.stashes = [];
  clearStash();
  store.selectedPath = null;
  store.selectedStaged = false;
  store.diff = "";
  clearCommit();
}

function dropLastRepo(path) {
  const last = localStorage.getItem("gitdesk.lastRepo");
  if (last && normPath(last) === normPath(path)) localStorage.removeItem("gitdesk.lastRepo");
}

export function selectedCommitInfo() {
  return store.commits.find((c) => c.hash === store.selectedCommit) || null;
}

export async function selectCommit(hash) {
  if (store.selectedCommit === hash) return;
  clearStash();
  store.selectedCommit = hash;
  store.commitPath = null;
  store.commitDiff = "";
  try {
    store.commitFiles = await invoke("commit_files", { hash });
    if (store.commitFiles.length) await selectCommitFile(store.commitFiles[0].path);
  } catch (e) { fail(e); store.commitFiles = []; }
}

export async function selectCommitFile(path) {
  store.commitPath = path;
  try {
    store.commitDiff = await invoke("commit_diff", { hash: store.selectedCommit, path });
  } catch (e) { fail(e); store.commitDiff = ""; }
}

// 选中左侧「贮藏」条目：底部改为显示该贮藏的文件改动与差异（类似选中提交）
export async function selectStash(reflog) {
  if (!reflog || store.selectedStash === reflog) return;
  clearCommit();
  store.selectedStash = reflog;
  store.stashPath = null;
  store.stashDiff = "";
  try {
    store.stashFiles = await invoke("stash_files", { reflog });
    if (store.stashFiles.length) await selectStashFile(store.stashFiles[0].path);
  } catch (e) { fail(e); store.stashFiles = []; }
}

export async function selectStashFile(path) {
  if (!store.selectedStash) return;
  store.stashPath = path;
  try {
    store.stashDiff = await invoke("stash_diff", { reflog: store.selectedStash, path });
  } catch (e) { fail(e); store.stashDiff = ""; }
}

export async function showFileAtCommit(hash, path) {
  try { return await invoke("show_file_at_commit", { hash, path }); }
  catch (e) { fail(e); return null; }
}

export async function stage(paths) {
  try {
    await invoke("stage_files", { paths });
    await refreshStatus();
    await refreshSummary();
  } catch (e) { fail(e); }
}

export async function unstage(paths) {
  try {
    await invoke("unstage_files", { paths });
    await refreshStatus();
    await refreshSummary();
  } catch (e) { fail(e); }
}

export async function ignorePaths(paths) {
  const n = await invoke("ignore_paths", { paths });
  await refreshAll();
  return n;
}

export async function stopTracking(paths) {
  await invoke("stop_tracking", { paths });
  await refreshAll();
}

export async function removePaths(paths) {
  await invoke("remove_paths", { paths });
  await refreshAll();
}

export async function resetPaths(paths) {
  await invoke("reset_paths", { paths });
  await refreshAll();
}

export async function discardFile(path, staged) {
  await invoke("discard_file", { path, staged });
  await refreshAll();
}

export async function stageHunk(path, header) {
  await invoke("stage_hunk", { path, header });
  await refreshAll();
}

export async function unstageHunk(path, header) {
  await invoke("unstage_hunk", { path, header });
  await refreshAll();
}

export async function discardHunk(path, header, staged) {
  await invoke("discard_hunk", { path, header, staged });
  await refreshAll();
}

export async function rollbackCommitFile(hash, path) {
  await invoke("rollback_commit_file", { hash, path });
  await refreshAll();
}

export async function rollbackCommitHunk(hash, path, header) {
  await invoke("rollback_commit_hunk", { hash, path, header });
  await refreshAll();
}

export async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand("copy"); } catch { ok = false; }
    ta.remove();
    return ok;
  }
}

export async function doCommit(message, amend) {
  const hash = await invoke("commit", { message, amend });
  await refreshAll();
  return hash;
}

export async function undoLastCommit() {
  const hash = await invoke("undo_last_commit");
  await refreshAll();
  return hash;
}

export async function createBranch(name, at) {
  await invoke("create_branch", { name, at });
  await refreshAll();
}

/** 工具栏「分支」：基于任意引用/提交创建分支，可选立即切换过去 */
export async function createBranchAt(name, at, checkout = false) {
  await invoke("create_branch", { name, at });
  if (checkout) {
    try {
      await invoke("checkout_branch", { name });
    } catch (e) {
      await refreshAll();
      throw `分支「${name}」已创建，但切换失败：${errText(e)}`;
    }
  }
  await refreshAll();
}

/** 工具栏「分支 → 删除分支」：本地 branch -d/-D，远端 push --delete，需要登录时复用登录弹窗 */
export async function deleteBranches(refs, force = false) {
  return syncRequest(() => invoke("delete_branches", { refs, force: !!force }));
}

/** 工具栏「合并」：把日志里选中的提交合并进当前分支，或用变基代替合并 */
export async function mergeBranch(source, { noFf = false, squash = false, noCommit = false, includeLog = false, rebase = false } = {}) {
  const res = rebase
    ? await invoke("rebase_onto", { source })
    : await invoke("merge_branch", {
        source,
        noFf: !!noFf,
        squash: !!squash,
        noCommit: !!noCommit,
        includeLog: !!includeLog,
      });
  await refreshAll();
  return res;
}

export async function createTag(name, hash, message) {
  await invoke("create_tag", { name, hash, message });
  await refreshAll();
}

export async function createPatch(hash, dir) {
  return await invoke("create_patch", { hash, dir });
}

export async function resetToCommit(hash, mode) {
  await invoke("reset_to_commit", { hash, mode });
  clearCommit();
  store.selectedPath = null;
  store.diff = "";
  await refreshAll();
}

export async function revertCommit(hash) {
  const short = await invoke("revert_commit", { hash });
  await refreshAll();
  return short;
}

export async function cherryPickCommit(hash) {
  const short = await invoke("cherry_pick_commit", { hash });
  await refreshAll();
  return short;
}

export async function checkoutCommit(hash) {
  const short = await invoke("checkout_commit", { hash });
  clearCommit();
  store.selectedPath = null;
  store.diff = "";
  await refreshAll();
  return short;
}

export async function checkoutBranch(name) {
  await invoke("checkout_branch", { name });
  clearCommit();
  store.selectedPath = null;
  store.diff = "";
  await refreshAll();
}

export async function stashSave({ message = "", keepIndex = false, includeUntracked = false } = {}) {
  const text = await invoke("stash_save", {
    message: message.trim() || null,
    keepIndex: !!keepIndex,
    includeUntracked: !!includeUntracked,
  });
  await refreshAll();
  return text;
}

export async function stashAction(action, reflog, reindex = false) {
  const cmd = { apply: "stash_apply", pop: "stash_pop", drop: "stash_drop" }[action];
  if (!cmd) throw "未知的贮藏操作";
  const args = cmd === "stash_drop" ? { reflog } : { reflog, reindex: !!reindex };
  const text = await invoke(cmd, args);
  // pop/drop 会让后续 reflog 索引前移，选中态不再可靠，直接回到工作区状态
  if (store.selectedStash) clearStash();
  await refreshAll();
  return text;
}

export async function doFetch() { return netOp(() => invoke("fetch")); }

function errText(e) {
  return typeof e === "string" ? e : (e && e.message) || String(e);
}

// 同步命令统一返回 { ok, code, message, detail }；需要登录时弹出登录框并自动重试一次
async function syncRequest(call) {
  let res;
  try {
    res = await call();
  } catch (e) {
    return { ok: false, code: "other", message: errText(e) };
  }
  if (res && res.code === "auth") {
    await showAuthPrompt(async () => {
      const again = await call();
      if (again && again.code === "auth") throw "远端仍需要登录";
      if (again && !again.ok) fail(again.message);
    });
    return { ok: false, code: "auth", needsAuth: true, message: res.message };
  }
  await refreshAll();
  return res || { ok: true, code: "ok", message: "" };
}

export async function doPull(strategy = "ff") {
  return syncRequest(() => invoke("pull", { strategy }));
}

export async function doPush(force = false) {
  return syncRequest(() => invoke("push", { force: !!force }));
}

export async function getDivergenceInfo() {
  try { return await invoke("divergence_info"); } catch { return null; }
}

export async function getPushedInfo() {
  try { return await invoke("commit_pushed_info"); } catch { return null; }
}

export async function refreshDivergence(fetchFirst = false) {
  if (fetchFirst) {
    try { await invoke("fetch"); } catch { /* 拉取远端失败时沿用现有远端引用 */ }
  }
  await refreshAll();
  const info = await getDivergenceInfo();
  if (store.syncPrompt) store.syncPrompt = { ...store.syncPrompt, info, fetchError: "" };
  return info;
}

export async function showDivergedPrompt(info, extra = {}) {
  const latest = info || await getDivergenceInfo();
  store.syncPrompt = { mode: "diverged", info: latest, autoPush: false, ...extra };
}

// 推送被拒或需要重新查看远端时：先 fetch 最新状态，再打开选择弹窗
export async function showSyncPrompt(mode, extra = {}) {
  let fetchError = "";
  try {
    await invoke("fetch");
  } catch (e) {
    const text = errText(e);
    if (text.includes("远端需要登录")) {
      await showAuthPrompt(async () => { await invoke("fetch"); });
      return { ok: false, code: "auth", needsAuth: true };
    }
    fetchError = text;
  }
  await refreshAll();
  const info = await getDivergenceInfo();
  store.syncPrompt = { mode, info, fetchError, ...extra };
  return { ok: true };
}

export async function rebaseContinue() {
  const res = await invoke("rebase_continue");
  await refreshAll();
  return res;
}

export async function rebaseAbort() {
  const res = await invoke("rebase_abort");
  await refreshAll();
  return res;
}

export async function mergeContinue() {
  const res = await invoke("merge_continue");
  await refreshAll();
  return res;
}

export function isRepoPulling(path) {
  return !!(path && store.pullingRepos[normPath(path)]);
}

export async function pullRepos(paths) {
  const list = [...new Set(paths.filter(Boolean))];
  const results = new Array(list.length);
  let idx = 0;
  async function worker() {
    while (idx < list.length) {
      const i = idx++;
      const p = list[i];
      const key = normPath(p);
      store.pullingRepos[key] = true;
      try {
        const r = await invoke("pull_repos", { paths: [p] });
        results[i] = (r && r[0]) || { path: p, ok: false, error: "拉取失败" };
      } catch (e) {
        results[i] = { path: p, ok: false, error: String(e) };
      } finally {
        delete store.pullingRepos[key];
      }
    }
  }
  try {
    await Promise.all(Array.from({ length: Math.min(4, list.length) }, () => worker()));
  } finally {
    for (const p of list) delete store.pullingRepos[normPath(p)];
    if (store.repo) await refreshAll();
    else scheduleBadges();
  }
  return results;
}

let pendingRetry = null;

async function netOp(run) {
  try {
    await run();
    await refreshAll();
    return { ok: true };
  } catch (e) {
    if (String(e).includes("远端需要登录")) {
      await showAuthPrompt(run);
      return { needsAuth: true };
    }
    throw e;
  }
}

function readRemoteUsers() {
  try { return JSON.parse(localStorage.getItem("gitdesk.remoteUsers")) || {}; } catch { return {}; }
}

async function showAuthPrompt(retry) {
  pendingRetry = retry || null;
  const info = { url: "", protocol: "", host: "", username: "" };
  try {
    const path = store.repo ? store.repo.path : "";
    Object.assign(info, await invoke("remote_info", { path }));
  } catch { /* 没有远端时保留空信息 */ }
  if (!info.username) info.username = readRemoteUsers()[info.host] || "";
  store.authPrompt = info;
}

export function promptRemoteLogin() {
  if (store.repo) return showAuthPrompt(null);
}

export function closeAuthPrompt() {
  store.authPrompt = null;
  pendingRetry = null;
}

export async function submitAuth(username, password) {
  const info = store.authPrompt;
  if (!info) return;
  await invoke("save_credential", {
    protocol: info.protocol,
    host: info.host,
    username,
    password,
  });
  const users = readRemoteUsers();
  users[info.host] = username.trim();
  localStorage.setItem("gitdesk.remoteUsers", JSON.stringify(users));
  const retry = pendingRetry;
  store.authPrompt = null;
  pendingRetry = null;
  if (retry) {
    try { await retry(); await refreshAll(); }
    catch (e) { fail(e); }
  }
}

export async function cloneRepo(url, dest) {
  const summary = await invoke("clone_repo", { url, dest });
  await openRepo(summary.path);
  return summary;
}

export async function initRepo(path, branch) {
  const summary = await invoke("init_repo", { path, branch });
  await openRepo(summary.path);
  return summary;
}

export async function abortMerge() {
  await invoke("abort_merge");
  await refreshAll();
}

const gToken = (id) => "g:" + id;
const rToken = (path) => "r:" + path;
const fToken = (id) => "f:" + id;
const pkey = (pid) => pid || "root";

const IS_WIN = /Windows/i.test(navigator.userAgent);
function normPath(p) { return (IS_WIN ? String(p || "").toLowerCase() : String(p || "")).replace(/\\/g, "/"); }
export function sameRepoPath(a, b) {
  if (!a || !b) return false;
  const left = normPath(a).replace(/\/+$/, "");
  const right = normPath(b).replace(/\/+$/, "");
  return left === right;
}
const baseName = (p) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;

export function isUnderFolder(path) {
  const p = normPath(path);
  for (const f of store.folders) {
    const r = normPath(f.path).replace(/\/+$/, "");
    if (p.startsWith(r + "/")) return true;
  }
  return false;
}

function persistFolders() {
  saveFolders(store.folders);
}

function persistGroups() {
  saveGroups({
    groups: store.groups,
    membership: store.membership,
    order: store.order,
    colors: store.colors,
    aliases: store.aliases,
    folded: store.folded,
    foldOpen: store.foldOpen,
  });
}

export function isTokenFolded(token) {
  return store.folded.includes(token);
}

export function foldToken(token) {
  if (!token || store.folded.includes(token)) return;
  store.folded.push(token);
  persistGroups();
}

export function unfoldToken(token) {
  const next = store.folded.filter((t) => t !== token);
  if (next.length === store.folded.length) return;
  store.folded = next;
  persistGroups();
}

export function isRepoFolded(path) {
  return isTokenFolded(rToken(path));
}

export function foldRepo(path) {
  if (path) foldToken(rToken(path));
}

export function unfoldRepo(path) {
  unfoldToken(rToken(path));
}

export function setFoldBoxOpen(open) {
  store.foldOpen = !!open;
  persistGroups();
}

export function toggleFoldBox() {
  setFoldBoxOpen(!store.foldOpen);
}

export function treeTokens(parentId) {
  const pid = parentId || null;
  const valid = [];
  for (const f of store.folders) if ((f.parentId || null) === pid) valid.push(fToken(f.id));
  for (const g of store.groups) if ((g.parentId || null) === pid) valid.push(gToken(g.id));
  for (const r of store.repos) {
    if (!r || typeof r.path !== "string" || !r.path) continue;
    if ((store.membership[r.path] || null) !== pid) continue;
    if (isUnderFolder(r.path)) continue;
    valid.push(rToken(r.path));
  }
  const validSet = new Set(valid);
  const out = (store.order[pkey(pid)] || []).filter((t) => validSet.has(t));
  const seen = new Set(out);
  for (const t of valid) if (!seen.has(t)) out.push(t);
  return out;
}

function insertToken(parentId, token, before) {
  const pid = parentId || null;
  const list = treeTokens(pid).filter((x) => x !== token);
  const i = before ? list.indexOf(before) : -1;
  if (i >= 0) list.splice(i, 0, token); else list.push(token);
  store.order[pkey(pid)] = list;
  persistGroups();
}

export function addGroup(name, parentId = null) {
  const pid = parentId || null;
  const g = { id: newId(), name: name || "新分组", parentId: pid, open: true };
  store.groups.push(g);
  if (pid) {
    const p = store.groups.find((x) => x.id === pid);
    if (p) p.open = true;
    persistGroups();
  }
  insertToken(pid, gToken(g.id), null);
  return g;
}

export async function scanFolder(id) {
  const f = store.folders.find((x) => x.id === id);
  if (!f) return [];
  try {
    const list = await invoke("scan_repos", { root: f.path });
    if (!store.folders.some((x) => x.id === id)) return [];
    store.folderScans[id] = list;
    scheduleBadges();
    return list;
  } catch (e) {
    fail(e);
    if (!store.folderScans[id]) store.folderScans[id] = [];
    return store.folderScans[id];
  }
}

export function addFolderProject(path, name = "") {
  const np = normPath(path).replace(/\/+$/, "");
  const same = store.folders.find((f) => {
    const r = normPath(f.path).replace(/\/+$/, "");
    return r === np || np.startsWith(r + "/");
  });
  if (same) {
    same.open = true;
    persistFolders();
    scanFolder(same.id);
    return same;
  }
  const f = { id: "d" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6), path, name: name || baseName(path), open: true, parentId: null };
  store.folders.push(f);
  persistFolders();
  insertToken(null, fToken(f.id), null);
  scanFolder(f.id);
  return f;
}

export function renameFolder(id, name) {
  const f = store.folders.find((x) => x.id === id);
  const v = (name || "").trim();
  if (f && v) { f.name = v; persistFolders(); }
}

export function toggleFolder(id) {
  const f = store.folders.find((x) => x.id === id);
  if (!f) return;
  f.open = !f.open;
  persistFolders();
  if (f.open) scanFolder(id);
}

export function moveFolder(id, parentId = null, before = null) {
  const f = store.folders.find((x) => x.id === id);
  if (!f) return;
  const target = parentId && store.groups.some((g) => g.id === parentId) ? parentId : null;
  const oldParent = f.parentId || null;
  store.order[pkey(oldParent)] = treeTokens(oldParent).filter((x) => x !== fToken(id));
  f.parentId = target;
  if (target) {
    const pg = store.groups.find((x) => x.id === target);
    if (pg) pg.open = true;
  }
  insertToken(target, fToken(id), before);
  persistFolders();
}

export function deleteFolder(id) {
  const f = store.folders.find((x) => x.id === id);
  if (!f) return;
  const base = normPath(f.path).replace(/\/+$/, "");
  const inside = (p) => normPath(p).startsWith(base + "/");
  const active = store.repo && inside(store.repo.path) ? store.repo.path : null;
  const kids = new Set((store.folderScans[id] || []).map((c) => c.path));
  for (const r of store.repos) if (inside(r.path)) kids.add(r.path);
  const pid = f.parentId || null;
  store.order[pkey(pid)] = (store.order[pkey(pid)] || []).filter((t) => t !== fToken(id));
  delete store.colors[fToken(id)];
  delete store.folderScans[id];
  store.folders = store.folders.filter((x) => x.id !== id);
  persistFolders();
  for (const p of kids) {
    const parent = store.membership[p] || null;
    if (parent) {
      store.order[pkey(parent)] = (store.order[pkey(parent)] || []).filter((t) => t !== rToken(p));
      delete store.membership[p];
    }
    removeRecent(p);
    delete store.aliases[p];
    delete store.colors[rToken(p)];
  }
  store.folded = store.folded.filter((t) => t !== fToken(id) && !(t.startsWith("r:") && kids.has(t.slice(2))));
  if (active) { clearCurrentRepo(); dropLastRepo(active); }
  store.repos = recentRepos();
  persistGroups();
  scheduleBadges();
}

export function renameGroup(id, name) {
  const g = store.groups.find((x) => x.id === id);
  if (g && name.trim()) { g.name = name.trim(); persistGroups(); }
}

export function renameRepo(path, name) {
  const n = (name || "").trim();
  if (n) store.aliases[path] = n;
  else delete store.aliases[path];
  persistGroups();
}

export function setItemColor(key, color) {
  if (color) store.colors[key] = color;
  else delete store.colors[key];
  persistGroups();
}

export function setGroupOpen(id, open) {
  const g = store.groups.find((x) => x.id === id);
  if (g && g.open !== open) { g.open = open; persistGroups(); }
}

export function toggleGroup(id) {
  const g = store.groups.find((x) => x.id === id);
  if (g) setGroupOpen(id, !g.open);
}

export function deleteGroup(id) {
  const g = store.groups.find((x) => x.id === id);
  if (!g) return;
  const parent = g.parentId || null;
  const kids = treeTokens(id);
  const list = treeTokens(parent);
  const i = list.indexOf(gToken(id));
  if (i >= 0) list.splice(i, 1, ...kids);
  else list.push(...kids);
  store.order[pkey(parent)] = list;
  delete store.order[id];
  delete store.colors[gToken(id)];
  store.folded = store.folded.filter((t) => t !== gToken(id));
  store.groups.forEach((x) => { if (x.parentId === id) x.parentId = parent; });
  for (const p of Object.keys(store.membership)) {
    if (store.membership[p] === id) {
      if (parent) store.membership[p] = parent;
      else delete store.membership[p];
    }
  }
  store.folders.forEach((x) => { if ((x.parentId || null) === id) x.parentId = parent; });
  store.groups = store.groups.filter((x) => x.id !== id);
  persistGroups();
  persistFolders();
}

export function moveRepo(path, groupId, before = null) {
  const target = groupId && store.groups.some((g) => g.id === groupId) ? groupId : null;
  const oldParent = store.membership[path] || null;
  store.order[pkey(oldParent)] = treeTokens(oldParent).filter((x) => x !== rToken(path));
  if (target) store.membership[path] = target;
  else delete store.membership[path];
  if (target) {
    const pg = store.groups.find((x) => x.id === target);
    if (pg) pg.open = true;
  }
  insertToken(target, rToken(path), before);
}

export function moveGroup(id, parentId, before = null) {
  const g = store.groups.find((x) => x.id === id);
  if (!g) return;
  const target = parentId && store.groups.some((x) => x.id === parentId) ? parentId : null;
  let cur = target;
  while (cur) {
    if (cur === id) return;
    const pg = store.groups.find((x) => x.id === cur);
    cur = pg ? pg.parentId : null;
  }
  const oldParent = g.parentId || null;
  store.order[pkey(oldParent)] = treeTokens(oldParent).filter((x) => x !== gToken(id));
  g.parentId = target;
  if (target) {
    const pg = store.groups.find((x) => x.id === target);
    if (pg) pg.open = true;
  }
  insertToken(target, gToken(id), before);
}

export function forgetRepo(path) {
  const parent = store.membership[path] || null;
  store.order[pkey(parent)] = treeTokens(parent).filter((x) => x !== rToken(path));
  removeRecent(path);
  delete store.membership[path];
  delete store.aliases[path];
  delete store.colors[rToken(path)];
  store.folded = store.folded.filter((t) => t !== rToken(path));
  const active = store.repo && normPath(store.repo.path) === normPath(path);
  store.repos = recentRepos();
  persistGroups();
  scheduleBadges();
  if (active) { clearCurrentRepo(); dropLastRepo(path); }
}