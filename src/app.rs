use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Key, SidePanel as EguiSidePanel, TopBottomPanel};

use crate::model::{
    CommitEntry, ExplorerPrompt, FileEntry, GitStatusSnapshot, OpenTab, SearchMatch, SidePanel,
    TabContent, ToastMessage,
};
use crate::services::fs::{self as fs_svc, SearchQuery};
use crate::services::git as git_svc;
use crate::services::syntax::SyntaxHighlighter;
use crate::services::terminal::TerminalSession;
use crate::services::tsserver::TsServerClient;
use crate::services::watcher::WorkspaceWatcher;
use crate::state;
use crate::theme::{self, Palette};
use crate::ui;
use crate::worker::{BackgroundWorker, WorkerEvent, WorkerTask};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    Terminal,
    Problems,
    References,
}

pub struct TerminalTab {
    pub id: usize,
    pub title: String,
    pub session: TerminalSession,
}

pub struct LightCodeApp {
    pub egui_ctx: egui::Context,
    pub root_path: Option<PathBuf>,
    pub active_panel: SidePanel,
    pub sidebar_open: bool,

    // Explorer
    pub dir_cache: HashMap<PathBuf, Vec<FileEntry>>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub selected_dir: Option<PathBuf>,
    pub workspace_files: Vec<FileEntry>,
    pub explorer_prompt: Option<ExplorerPrompt>,
    pub explorer_prompt_input: String,
    pub focus_explorer_prompt: bool,

    // Tabs & Editor
    pub tabs: Vec<OpenTab>,
    pub active_tab: usize,
    pub nav_history: Vec<PathBuf>,
    pub nav_index: Option<usize>,
    pub word_wrap: bool,
    pub diff_split: bool,
    pub syntax: SyntaxHighlighter,

    // Code Search
    pub search_query: String,
    pub search_replace_query: String,
    pub search_replace_open: bool,
    pub search_preserve_case: bool,
    pub search_details_open: bool,
    pub search_include_glob: String,
    pub search_exclude_glob: String,
    pub search_case_sensitive: bool,
    pub search_whole_word: bool,
    pub search_regex: bool,
    pub search_results: Vec<SearchMatch>,
    pub search_collapsed_files: HashSet<String>,
    pub search_truncated: bool,
    pub search_error: Option<String>,
    pub focus_search_input: bool,

    // In-file Find & Replace (Ctrl+F / Ctrl+H)
    pub find_open: bool,
    pub find_replace_open: bool,
    pub find_query: String,
    pub find_replace_query: String,
    pub find_case_sensitive: bool,
    pub find_active_match: usize,
    pub focus_find_input: bool,

    // Source Control
    pub git_status: GitStatusSnapshot,
    pub git_log: Vec<CommitEntry>,
    pub git_changes_open: bool,
    pub git_graph_open: bool,
    pub commit_message: String,
    pub branch_popup_open: bool,
    pub branch_list: Vec<String>,
    pub new_branch_name: String,

    // Quick Open (Ctrl+P)
    pub quick_open_visible: bool,
    pub quick_open_query: String,
    pub quick_open_selected: usize,
    pub focus_quick_open: bool,

    // Terminal & Problems bottom panel (Ctrl+")
    pub terminal_open: bool,
    pub bottom_tab: BottomTab,
    pub terminal_height: f32,
    pub focus_terminal_input: bool,
    pub terminals: Vec<TerminalTab>,
    pub active_terminal: usize,
    pub next_terminal_id: usize,

    // TypeScript Language Server (tsserver)
    pub ts_server: TsServerClient,
    pub ts_hover_target: Option<(PathBuf, usize, usize)>,
    pub ts_hover_since: Option<Instant>,
    pub ts_hover_requested: bool,
    pub ts_pending_sync: Option<(PathBuf, String, Instant)>,
    pub last_cursor_pos: Option<(PathBuf, usize, usize)>,

    // Live File Watcher (Auto-Reload)
    pub watcher: WorkspaceWatcher,
    pub watcher_pending_files: HashSet<PathBuf>,
    pub watcher_pending_tree: bool,
    pub watcher_pending_git: bool,
    pub watcher_last_event: Option<Instant>,

    // Async worker & toast
    pub worker: BackgroundWorker,
    pub toast: Option<(ToastMessage, Instant)>,
}

impl LightCodeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_folder: Option<PathBuf>) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        let persisted = state::load();
        let worker = BackgroundWorker::spawn(cc.egui_ctx.clone());

        let mut app = Self {
            egui_ctx: cc.egui_ctx.clone(),
            root_path: None,
            active_panel: SidePanel::Explorer,
            sidebar_open: true,
            dir_cache: HashMap::new(),
            expanded_dirs: HashSet::new(),
            selected_dir: None,
            workspace_files: Vec::new(),
            explorer_prompt: None,
            explorer_prompt_input: String::new(),
            focus_explorer_prompt: false,
            tabs: Vec::new(),
            active_tab: 0,
            nav_history: Vec::new(),
            nav_index: None,
            word_wrap: persisted.word_wrap,
            diff_split: persisted.diff_split,
            syntax: SyntaxHighlighter::new(),
            search_query: String::new(),
            search_replace_query: String::new(),
            search_replace_open: false,
            search_preserve_case: false,
            search_details_open: false,
            search_include_glob: String::new(),
            search_exclude_glob: String::new(),
            search_case_sensitive: false,
            search_whole_word: false,
            search_regex: false,
            search_results: Vec::new(),
            search_collapsed_files: HashSet::new(),
            search_truncated: false,
            search_error: None,
            focus_search_input: false,
            find_open: false,
            find_replace_open: false,
            find_query: String::new(),
            find_replace_query: String::new(),
            find_case_sensitive: false,
            find_active_match: 0,
            focus_find_input: false,
            git_status: GitStatusSnapshot::default(),
            git_log: Vec::new(),
            git_changes_open: true,
            git_graph_open: true,
            commit_message: String::new(),
            branch_popup_open: false,
            branch_list: Vec::new(),
            new_branch_name: String::new(),
            quick_open_visible: false,
            quick_open_query: String::new(),
            quick_open_selected: 0,
            focus_quick_open: false,
            terminal_open: false,
            bottom_tab: BottomTab::Terminal,
            terminal_height: persisted.terminal_height.clamp(120.0, 500.0),
            focus_terminal_input: false,
            terminals: Vec::new(),
            active_terminal: 0,
            next_terminal_id: 1,
            ts_server: TsServerClient::new(),
            ts_hover_target: None,
            ts_hover_since: None,
            ts_hover_requested: false,
            ts_pending_sync: None,
            last_cursor_pos: None,
            watcher: WorkspaceWatcher::new(),
            watcher_pending_files: HashSet::new(),
            watcher_pending_tree: false,
            watcher_pending_git: false,
            watcher_last_event: None,
            worker,
            toast: None,
        };

        let restoring_persisted = initial_folder.is_none();
        let target = initial_folder.or_else(|| persisted.last_folder.clone().map(PathBuf::from));
        if let Some(dir) = target.filter(|p| p.is_dir()) {
            app.open_workspace(dir.clone());
            if restoring_persisted && !persisted.open_tabs.is_empty() {
                for saved in &persisted.open_tabs {
                    let p = PathBuf::from(saved);
                    if p.is_file() {
                        let rel = fs_svc::to_rel_slash(&dir, &p);
                        app.open_file(p, rel, None);
                    }
                }
                if let Some(active_saved) = &persisted.active_tab_path {
                    let active_key = normalize_path_key(&PathBuf::from(active_saved));
                    if let Some(idx) = app
                        .tabs
                        .iter()
                        .position(|t| !t.is_diff() && normalize_path_key(&t.path) == active_key)
                    {
                        app.active_tab = idx;
                    }
                }
                app.save_persisted_state();
            }
        }
        app
    }

    pub fn save_persisted_state(&self) {
        let open_tabs: Vec<String> = self
            .tabs
            .iter()
            .filter(|t| !t.is_diff())
            .map(|t| t.path.to_string_lossy().to_string())
            .collect();
        let active_tab_path = self
            .tabs
            .get(self.active_tab)
            .filter(|t| !t.is_diff())
            .map(|t| t.path.to_string_lossy().to_string());
        state::save(
            self.root_path.as_deref(),
            self.terminal_height,
            self.word_wrap,
            self.diff_split,
            open_tabs,
            active_tab_path,
        );
    }

    pub fn prompt_open_folder(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.open_workspace(folder);
        }
    }

    pub fn open_workspace(&mut self, dir: PathBuf) {
        self.root_path = Some(dir.clone());
        self.save_persisted_state();
        self.tabs.clear();
        self.active_tab = 0;
        self.nav_history.clear();
        self.nav_index = None;
        self.dir_cache.clear();
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(dir.clone());
        self.selected_dir = Some(dir.clone());
        self.explorer_prompt = None;
        self.explorer_prompt_input.clear();
        self.search_results.clear();
        self.search_error = None;
        self.commit_message.clear();
        self.ts_server.stop();
        self.watcher_pending_files.clear();
        self.watcher_pending_tree = false;
        self.watcher_pending_git = false;
        self.watcher_last_event = None;
        self.watcher.watch(&dir, self.egui_ctx.clone());

        self.refresh_workspace();

        // Reset terminals to new workspace
        self.terminals.clear();
        self.active_terminal = 0;
        self.next_terminal_id = 1;
        if self.terminal_open {
            self.spawn_terminal();
        }
    }

    pub fn refresh_workspace(&mut self) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let root_children = fs_svc::list_dir_children(&root, &root);
        self.dir_cache.clear();
        self.dir_cache.insert(root.clone(), root_children);

        let expanded_copy: Vec<PathBuf> = self.expanded_dirs.iter().cloned().collect();
        for dir in expanded_copy {
            if dir.is_dir() && dir != root {
                self.dir_cache
                    .insert(dir.clone(), fs_svc::list_dir_children(&root, &dir));
            }
        }

        self.worker.send(WorkerTask::IndexWorkspace(root.clone()));
        self.worker.send(WorkerTask::RefreshGit(root));
    }

    pub fn request_git_refresh(&mut self) {
        if let Some(root) = self.root_path.clone() {
            self.worker.send(WorkerTask::RefreshGit(root));
        }
    }

    pub fn request_search(&mut self) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let query = self.current_search_query();
        self.worker.send(WorkerTask::SearchWorkspace { root, query });
    }

    fn current_search_query(&self) -> SearchQuery {
        SearchQuery {
            query: self.search_query.clone(),
            case_sensitive: self.search_case_sensitive,
            whole_word: self.search_whole_word,
            use_regex: self.search_regex,
            include_glob: self.search_include_glob.clone(),
            exclude_glob: self.search_exclude_glob.clone(),
        }
    }

    pub fn collapse_all_folders(&mut self) {
        let root = self.root_path.clone();
        self.expanded_dirs.clear();
        if let Some(r) = root {
            self.expanded_dirs.insert(r.clone());
            self.selected_dir = Some(r);
        }
    }

    pub fn begin_explorer_new_file(&mut self, parent_dir: PathBuf) {
        self.expanded_dirs.insert(parent_dir.clone());
        self.selected_dir = Some(parent_dir.clone());
        self.explorer_prompt = Some(ExplorerPrompt::NewFile { parent_dir });
        self.explorer_prompt_input.clear();
        self.focus_explorer_prompt = true;
    }

    pub fn begin_explorer_new_folder(&mut self, parent_dir: PathBuf) {
        self.expanded_dirs.insert(parent_dir.clone());
        self.selected_dir = Some(parent_dir.clone());
        self.explorer_prompt = Some(ExplorerPrompt::NewFolder { parent_dir });
        self.explorer_prompt_input.clear();
        self.focus_explorer_prompt = true;
    }

    pub fn begin_explorer_rename(&mut self, path: PathBuf, original_name: String) {
        self.explorer_prompt_input = original_name.clone();
        self.explorer_prompt = Some(ExplorerPrompt::Rename { path, original_name });
        self.focus_explorer_prompt = true;
    }

    pub fn submit_explorer_prompt(&mut self) {
        let Some(prompt) = self.explorer_prompt.take() else {
            return;
        };
        let input = std::mem::take(&mut self.explorer_prompt_input);
        let Some(root) = self.root_path.clone() else {
            return;
        };

        match prompt {
            ExplorerPrompt::NewFile { parent_dir } => match fs_svc::create_file(&parent_dir, &input) {
                Ok(new_path) => {
                    self.expanded_dirs.insert(parent_dir);
                    self.refresh_workspace();
                    let rel = fs_svc::to_rel_slash(&root, &new_path);
                    self.open_file(new_path, rel, None);
                    self.set_toast("File created.", false);
                }
                Err(e) => self.set_toast(e, true),
            },
            ExplorerPrompt::NewFolder { parent_dir } => {
                match fs_svc::create_folder(&parent_dir, &input) {
                    Ok(new_dir) => {
                        self.expanded_dirs.insert(parent_dir);
                        self.expanded_dirs.insert(new_dir);
                        self.refresh_workspace();
                        self.set_toast("Folder created.", false);
                    }
                    Err(e) => self.set_toast(e, true),
                }
            }
            ExplorerPrompt::Rename { path, original_name } => {
                match fs_svc::rename_entry(&path, &input) {
                    Ok(new_path) => {
                        let new_rel = fs_svc::to_rel_slash(&root, &new_path);
                        let new_title = new_path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| input.trim().to_string());
                        for tab in &mut self.tabs {
                            if tab.path == path {
                                tab.path = new_path.clone();
                                tab.rel_path = new_rel.clone();
                                tab.title = new_title.clone();
                            }
                        }
                        self.refresh_workspace();
                        if new_title != original_name {
                            self.set_toast(format!("Renamed to {new_title}"), false);
                        }
                    }
                    Err(e) => self.set_toast(e, true),
                }
            }
        }
    }

    pub fn delete_explorer_entry(&mut self, path: PathBuf, is_dir: bool) {
        match fs_svc::delete_entry(&path, is_dir) {
            Ok(()) => {
                self.tabs.retain(|t| t.path != path && !t.path.starts_with(&path));
                if self.tabs.is_empty() {
                    self.active_tab = 0;
                } else if self.active_tab >= self.tabs.len() {
                    self.active_tab = self.tabs.len() - 1;
                }
                if self.selected_dir.as_ref() == Some(&path) {
                    self.selected_dir = self.root_path.clone();
                }
                self.refresh_workspace();
                self.set_toast("Deleted.", false);
            }
            Err(e) => self.set_toast(e, true),
        }
    }

    pub fn open_file(&mut self, path: PathBuf, rel_path: String, line: Option<usize>) {
        self.open_file_internal(path, rel_path, line, true);
    }

    fn open_file_internal(
        &mut self,
        path: PathBuf,
        rel_path: String,
        line: Option<usize>,
        record_history: bool,
    ) {
        if record_history {
            self.record_nav(&path);
        }
        if let Some(idx) = self.tabs.iter().position(|t| !t.is_diff() && t.path == path) {
            self.active_tab = idx;
            if let Some(ln) = line {
                self.tabs[idx].scroll_to_line = Some(ln);
                if let TabContent::File { highlight_line, .. } = &mut self.tabs[idx].content {
                    *highlight_line = Some(ln);
                }
            }
            self.save_persisted_state();
            return;
        }

        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| rel_path.clone());

        let content = match fs_svc::read_text_file(&path) {
            Ok(text) => {
                if TsServerClient::is_ts_js_file(&path) {
                    if let Some(root) = self.root_path.clone() {
                        self.ts_server.ensure_started(&root, self.egui_ctx.clone());
                        self.ts_server.open_or_update(&path, &text);
                    }
                }
                TabContent::File {
                    original: text.clone(),
                    text,
                    highlight_line: line,
                }
            }
            Err(err) => TabContent::Error(err),
        };

        self.tabs.push(OpenTab {
            title,
            path,
            rel_path,
            content,
            scroll_to_line: line,
        });
        self.active_tab = self.tabs.len() - 1;
        self.save_persisted_state();
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.active_tab = idx;
            if !self.tabs[idx].is_diff() {
                let p = self.tabs[idx].path.clone();
                self.record_nav(&p);
            }
            self.save_persisted_state();
        }
    }

    fn record_nav(&mut self, path: &std::path::Path) {
        if let Some(cur) = self.nav_index {
            if self.nav_history.get(cur).map(|p| p.as_path()) == Some(path) {
                return;
            }
            self.nav_history.truncate(cur + 1);
        }
        self.nav_history.push(path.to_path_buf());
        if self.nav_history.len() > 60 {
            self.nav_history.remove(0);
        }
        self.nav_index = Some(self.nav_history.len() - 1);
    }

    pub fn can_nav_back(&self) -> bool {
        matches!(self.nav_index, Some(i) if i > 0)
    }

    pub fn can_nav_forward(&self) -> bool {
        matches!(self.nav_index, Some(i) if i + 1 < self.nav_history.len())
    }

    pub fn nav_back(&mut self) {
        if let Some(i) = self.nav_index {
            if i > 0 {
                let target_idx = i - 1;
                self.nav_index = Some(target_idx);
                if let Some(path) = self.nav_history.get(target_idx).cloned() {
                    self.open_nav_target(path);
                }
            }
        }
    }

    pub fn nav_forward(&mut self) {
        if let Some(i) = self.nav_index {
            if i + 1 < self.nav_history.len() {
                let target_idx = i + 1;
                self.nav_index = Some(target_idx);
                if let Some(path) = self.nav_history.get(target_idx).cloned() {
                    self.open_nav_target(path);
                }
            }
        }
    }

    fn open_nav_target(&mut self, path: PathBuf) {
        if !path.is_file() {
            return;
        }
        let rel = self
            .root_path
            .as_deref()
            .map(|r| fs_svc::to_rel_slash(r, &path))
            .unwrap_or_else(|| {
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string())
            });
        self.open_file_internal(path, rel, None, false);
    }

    pub fn close_all_tabs(&mut self) {
        for tab in self.tabs.drain(..) {
            if !tab.is_diff() {
                self.ts_server.close_file(&tab.path);
            }
        }
        self.active_tab = 0;
        self.save_persisted_state();
    }

    pub fn close_saved_tabs(&mut self) {
        let mut kept = Vec::new();
        let active_path = self.tabs.get(self.active_tab).map(|t| t.path.clone());
        for tab in self.tabs.drain(..) {
            if tab.is_dirty() {
                kept.push(tab);
            } else if !tab.is_diff() {
                self.ts_server.close_file(&tab.path);
            }
        }
        self.tabs = kept;
        if let Some(ap) = active_path {
            self.active_tab = self
                .tabs
                .iter()
                .position(|t| t.path == ap)
                .unwrap_or(0);
        } else {
            self.active_tab = 0;
        }
        self.save_persisted_state();
    }

    pub fn close_other_tabs(&mut self, keep_idx: usize) {
        if keep_idx >= self.tabs.len() {
            return;
        }
        let mut kept = Vec::with_capacity(1);
        for (i, tab) in self.tabs.drain(..).enumerate() {
            if i == keep_idx {
                kept.push(tab);
            } else if !tab.is_diff() {
                self.ts_server.close_file(&tab.path);
            }
        }
        self.tabs = kept;
        self.active_tab = 0;
        self.save_persisted_state();
    }

    pub fn close_tabs_to_right(&mut self, idx: usize) {
        if idx + 1 >= self.tabs.len() {
            return;
        }
        for tab in self.tabs.drain((idx + 1)..) {
            if !tab.is_diff() {
                self.ts_server.close_file(&tab.path);
            }
        }
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len().saturating_sub(1);
        }
        self.save_persisted_state();
    }

    pub fn open_diff(&mut self, rel_path: String, staged: bool, untracked: bool) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let lines = git_svc::get_diff(&root, &rel_path, staged, untracked);
        let split_rows = git_svc::build_split_diff_rows(&lines, false);
        let first_change = split_rows
            .iter()
            .position(|r| !r.is_banner && (r.left_kind == crate::model::DiffLineKind::Remove || r.right_kind == crate::model::DiffLineKind::Add))
            .map(|idx| idx + 1);
        let abs_path = root.join(&rel_path);
        let title = rel_path.rsplit('/').next().unwrap_or(&rel_path).to_string();

        if let Some(idx) = self.tabs.iter().position(|t| t.is_diff() && t.rel_path == rel_path) {
            self.tabs[idx].content = TabContent::Diff {
                staged,
                lines,
                split_rows,
            };
            self.tabs[idx].scroll_to_line = first_change;
            self.active_tab = idx;
            return;
        }

        self.tabs.push(OpenTab {
            title,
            path: abs_path,
            rel_path,
            content: TabContent::Diff {
                staged,
                lines,
                split_rows,
            },
            scroll_to_line: first_change,
        });
        self.active_tab = self.tabs.len() - 1;
    }

    pub fn open_commit_diff(&mut self, hash: String, short_hash: String, subject: String) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let lines = git_svc::get_commit_diff(&root, &hash);
        let split_rows = git_svc::build_split_diff_rows(&lines, true);
        let rel_key = format!("commit:{short_hash}");
        let title = format!("{short_hash} {subject}").chars().take(28).collect();

        if let Some(idx) = self.tabs.iter().position(|t| t.rel_path == rel_key) {
            self.tabs[idx].content = TabContent::Diff {
                staged: false,
                lines,
                split_rows,
            };
            self.active_tab = idx;
            return;
        }

        self.tabs.push(OpenTab {
            title,
            path: root.join(&short_hash),
            rel_path: rel_key,
            content: TabContent::Diff {
                staged: false,
                lines,
                split_rows,
            },
            scroll_to_line: None,
        });
        self.active_tab = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            let removed = self.tabs.remove(idx);
            if !removed.is_diff() {
                self.ts_server.close_file(&removed.path);
            }
            if self.tabs.is_empty() {
                self.active_tab = 0;
            } else if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }
            self.save_persisted_state();
        }
    }

    pub fn save_active_tab(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        let idx = self.active_tab.min(self.tabs.len() - 1);
        let tab = &mut self.tabs[idx];
        let mut ts_sync: Option<(PathBuf, String)> = None;
        if let TabContent::File { text, original, .. } = &mut tab.content {
            match fs_svc::save_text_file(&tab.path, text) {
                Ok(()) => {
                    *original = text.clone();
                    let name = tab.title.clone();
                    if TsServerClient::is_ts_js_file(&tab.path) {
                        ts_sync = Some((tab.path.clone(), text.clone()));
                    }
                    self.set_toast(format!("Saved {name}"), false);
                    self.request_git_refresh();
                }
                Err(err) => self.set_toast(err, true),
            }
        }
        if let Some((path, content)) = ts_sync {
            if let Some(root) = self.root_path.clone() {
                self.ts_server.ensure_started(&root, self.egui_ctx.clone());
                self.ts_server.open_or_update(&path, &content);
            }
        }
    }

    pub fn active_file_rel(&self) -> Option<&str> {
        self.tabs
            .get(self.active_tab)
            .filter(|t| !t.is_diff())
            .map(|t| t.rel_path.as_str())
    }

    pub fn run_replace_in_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let query = self.current_search_query();
        match fs_svc::replace_in_files(
            &paths,
            &query,
            &self.search_replace_query,
            self.search_preserve_case,
        ) {
            Ok((files_changed, count)) => {
                for tab in &mut self.tabs {
                    if !tab.is_diff() && paths.contains(&tab.path) {
                        if let Ok(fresh) = fs_svc::read_text_file(&tab.path) {
                            if let TabContent::File { text, original, .. } = &mut tab.content {
                                *text = fresh.clone();
                                *original = fresh;
                            }
                        }
                    }
                }
                self.set_toast(
                    format!("Replaced {count} match(es) in {files_changed} file(s)."),
                    false,
                );
                self.request_search();
                self.request_git_refresh();
            }
            Err(e) => self.set_toast(e, true),
        }
    }

    pub fn clear_search(&mut self) {
        self.search_query.clear();
        self.search_results.clear();
        self.search_collapsed_files.clear();
        self.search_truncated = false;
        self.search_error = None;
    }

    pub fn collapse_all_search_files(&mut self) {
        let all_files: HashSet<String> = self
            .search_results
            .iter()
            .map(|m| m.rel_path.clone())
            .collect();
        if self.search_collapsed_files.len() == all_files.len() {
            self.search_collapsed_files.clear();
        } else {
            self.search_collapsed_files = all_files;
        }
    }

    pub fn spawn_terminal(&mut self) {
        let cwd = self
            .root_path
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let id = self.next_terminal_id;
        self.next_terminal_id += 1;
        let mut session = TerminalSession::new();
        session.start(&cwd, self.egui_ctx.clone());
        self.terminals.push(TerminalTab {
            id,
            title: format!("pwsh {id}"),
            session,
        });
        self.active_terminal = self.terminals.len() - 1;
        self.terminal_open = true;
        self.bottom_tab = BottomTab::Terminal;
        self.focus_terminal_input = true;
    }

    pub fn close_terminal(&mut self, idx: usize) {
        if idx < self.terminals.len() {
            let mut removed = self.terminals.remove(idx);
            removed.session.stop();
            if self.terminals.is_empty() {
                self.active_terminal = 0;
                self.terminal_open = false;
            } else if self.active_terminal >= self.terminals.len() {
                self.active_terminal = self.terminals.len() - 1;
            }
        }
    }

    pub fn active_terminal_mut(&mut self) -> Option<&mut TerminalTab> {
        if self.terminals.is_empty() {
            return None;
        }
        let idx = self.active_terminal.min(self.terminals.len() - 1);
        self.active_terminal = idx;
        self.terminals.get_mut(idx)
    }

    pub fn any_terminal_busy(&self) -> bool {
        self.terminals.iter().any(|t| t.session.is_busy())
    }

    pub fn toggle_terminal(&mut self) {
        if self.terminal_open && self.bottom_tab == BottomTab::Terminal {
            self.terminal_open = false;
        } else {
            self.terminal_open = true;
            self.bottom_tab = BottomTab::Terminal;
            if self.terminals.is_empty() {
                self.spawn_terminal();
            } else {
                let cwd = self
                    .root_path
                    .clone()
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                let ctx = self.egui_ctx.clone();
                if let Some(term) = self.active_terminal_mut() {
                    if !term.session.running {
                        term.session.start(&cwd, ctx);
                    }
                }
                self.focus_terminal_input = true;
            }
        }
    }

    pub fn open_references_panel(&mut self) {
        self.terminal_open = true;
        self.bottom_tab = BottomTab::References;
    }

    pub fn refresh_branch_list(&mut self) {
        if let Some(root) = self.root_path.clone() {
            self.branch_list = git_svc::list_branches(&root);
        } else {
            self.branch_list.clear();
        }
    }

    pub fn git_checkout_branch(&mut self, branch: &str) {
        if let Some(root) = self.root_path.clone() {
            match git_svc::checkout_branch(&root, branch) {
                Ok(_) => {
                    self.branch_popup_open = false;
                    self.set_toast(format!("Switched to branch '{branch}'"), false);
                    self.refresh_workspace();
                }
                Err(e) => self.set_toast(format!("Checkout failed: {e}"), true),
            }
        }
    }

    pub fn git_create_branch(&mut self, name: &str) {
        if let Some(root) = self.root_path.clone() {
            let trimmed = name.trim().to_string();
            match git_svc::create_branch(&root, &trimmed) {
                Ok(_) => {
                    self.new_branch_name.clear();
                    self.branch_popup_open = false;
                    self.set_toast(format!("Created & switched to '{trimmed}'"), false);
                    self.refresh_workspace();
                }
                Err(e) => self.set_toast(format!("Create branch failed: {e}"), true),
            }
        }
    }

    pub fn open_problems_panel(&mut self) {
        if self.terminal_open && self.bottom_tab == BottomTab::Problems {
            self.terminal_open = false;
        } else {
            self.terminal_open = true;
            self.bottom_tab = BottomTab::Problems;
        }
    }

    pub fn toggle_word_wrap(&mut self) {
        self.word_wrap = !self.word_wrap;
        self.save_persisted_state();
        self.set_toast(
            if self.word_wrap { "Word Wrap: On" } else { "Word Wrap: Off" },
            false,
        );
    }

    // --- Git actions (local ops instant, network ops async via BackgroundWorker) ---

    pub fn git_stage(&mut self, rel: &str) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_svc::stage_file(&root, rel) {
                self.set_toast(e, true);
            }
            self.request_git_refresh();
        }
    }

    pub fn git_stage_all(&mut self) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_svc::stage_all(&root) {
                self.set_toast(e, true);
            }
            self.request_git_refresh();
        }
    }

    pub fn git_unstage(&mut self, rel: &str) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_svc::unstage_file(&root, rel) {
                self.set_toast(e, true);
            }
            self.request_git_refresh();
        }
    }

    pub fn git_unstage_all(&mut self) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_svc::unstage_all(&root) {
                self.set_toast(e, true);
            }
            self.request_git_refresh();
        }
    }

    pub fn git_discard(&mut self, rel: &str, untracked: bool) {
        if let Some(root) = self.root_path.clone() {
            match git_svc::discard_file(&root, rel, untracked) {
                Ok(()) => self.set_toast(format!("Discarded {rel}"), false),
                Err(e) => self.set_toast(e, true),
            }
            self.refresh_workspace();
        }
    }

    pub fn git_commit(&mut self) {
        if let Some(root) = self.root_path.clone() {
            if self.git_status.staged.is_empty() && self.git_status.total_changes() > 0 {
                if let Err(e) = git_svc::stage_all(&root) {
                    self.set_toast(e, true);
                    return;
                }
            }
            let msg = self.commit_message.clone();
            match git_svc::commit(&root, &msg) {
                Ok(_) => {
                    self.commit_message.clear();
                    self.set_toast("Committed changes.", false);
                    self.request_git_refresh();
                }
                Err(e) => self.set_toast(e, true),
            }
        }
    }

    pub fn git_commit_and_push(&mut self) {
        if let Some(root) = self.root_path.clone() {
            if self.git_status.staged.is_empty() && self.git_status.total_changes() > 0 {
                if let Err(e) = git_svc::stage_all(&root) {
                    self.set_toast(e, true);
                    return;
                }
            }
            let message = std::mem::take(&mut self.commit_message);
            self.worker
                .send(WorkerTask::GitCommitAndPush { root, message });
        }
    }

    pub fn git_push(&mut self) {
        if let Some(root) = self.root_path.clone() {
            self.worker.send(WorkerTask::GitPush(root));
        }
    }

    pub fn git_pull(&mut self) {
        if let Some(root) = self.root_path.clone() {
            self.worker.send(WorkerTask::GitPull(root));
        }
    }

    pub fn git_fetch(&mut self) {
        if let Some(root) = self.root_path.clone() {
            self.worker.send(WorkerTask::GitFetch(root));
        }
    }

    pub fn git_sync(&mut self) {
        if let Some(root) = self.root_path.clone() {
            self.worker.send(WorkerTask::GitSync(root));
        }
    }

    fn set_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some((
            ToastMessage {
                text: text.into(),
                is_error,
            },
            Instant::now(),
        ));
    }

    fn poll_file_watcher(&mut self) {
        let batch = self.watcher.poll();
        if !batch.is_empty() {
            self.watcher_pending_files.extend(batch.changed_files);
            self.watcher_pending_tree |= batch.tree_changed;
            self.watcher_pending_git |= batch.git_changed;
            self.watcher_last_event = Some(Instant::now());
        }

        let Some(last) = self.watcher_last_event else {
            return;
        };
        if last.elapsed() < Duration::from_millis(250) {
            return;
        }

        self.watcher_last_event = None;
        let changed_files = std::mem::take(&mut self.watcher_pending_files);
        let tree_changed = std::mem::take(&mut self.watcher_pending_tree);
        let git_changed = std::mem::take(&mut self.watcher_pending_git);

        let normalized_changed: HashSet<String> = changed_files
            .iter()
            .map(|p| normalize_path_key(p))
            .collect();

        // 1. Auto-reload clean open file tabs & refresh open diff tabs
        let root_opt = self.root_path.clone();
        let mut ts_updates: Vec<(PathBuf, String)> = Vec::new();
        for tab in &mut self.tabs {
            let tab_key = normalize_path_key(&tab.path);
            let matched = tree_changed || normalized_changed.contains(&tab_key);
            if !matched {
                continue;
            }
            match &mut tab.content {
                TabContent::File { text, original, .. } => {
                    // Never clobber unsaved user edits
                    if text == original && tab.path.is_file() {
                        if let Ok(fresh) = fs_svc::read_text_file(&tab.path) {
                            if fresh != *text {
                                *text = fresh.clone();
                                *original = fresh.clone();
                                if TsServerClient::is_ts_js_file(&tab.path) {
                                    ts_updates.push((tab.path.clone(), fresh));
                                }
                            }
                        }
                    }
                }
                TabContent::Diff {
                    staged,
                    lines,
                    split_rows,
                } => {
                    if !tab.rel_path.starts_with("commit:") {
                        if let Some(root) = &root_opt {
                            let untracked = self
                                .git_status
                                .untracked
                                .iter()
                                .any(|e| e.rel_path == tab.rel_path);
                            *lines = git_svc::get_diff(root, &tab.rel_path, *staged, untracked);
                            *split_rows = git_svc::build_split_diff_rows(lines, false);
                        }
                    }
                }
                TabContent::Error(_) => {}
            }
        }
        if let Some(root) = &root_opt {
            for (path, content) in ts_updates {
                self.ts_server.ensure_started(root, self.egui_ctx.clone());
                self.ts_server.open_or_update(&path, &content);
            }
        }

        // 2. Refresh Explorer tree & quick-open index on create/remove/rename
        if tree_changed {
            if let Some(root) = &root_opt {
                self.dir_cache
                    .insert(root.clone(), fs_svc::list_dir_children(root, root));
                let expanded_copy: Vec<PathBuf> = self.expanded_dirs.iter().cloned().collect();
                for dir in expanded_copy {
                    if dir.is_dir() && &dir != root {
                        self.dir_cache
                            .insert(dir.clone(), fs_svc::list_dir_children(root, &dir));
                    }
                }
                self.worker.send(WorkerTask::IndexWorkspace(root.clone()));
            }
        }

        // 3. Refresh Git status & graph
        if git_changed {
            self.request_git_refresh();
        }
    }

    fn poll_ts_jumps(&mut self) {
        if let Some((_, _, at)) = &self.ts_pending_sync {
            if at.elapsed() >= Duration::from_millis(260) {
                if let Some((path, content, _)) = self.ts_pending_sync.take() {
                    if let Some(root) = self.root_path.clone() {
                        self.ts_server.ensure_started(&root, self.egui_ctx.clone());
                        self.ts_server.open_or_update(&path, &content);
                    }
                }
            }
        }
        if self.ts_server.take_references_updated() {
            self.open_references_panel();
        }
        if let Some(loc) = self.ts_server.take_pending_jump() {
            if loc.file.is_file() {
                let rel = self
                    .root_path
                    .as_deref()
                    .map(|r| fs_svc::to_rel_slash(r, &loc.file))
                    .unwrap_or_else(|| {
                        loc.file
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| loc.file.to_string_lossy().to_string())
                    });
                self.open_file(loc.file, rel, Some(loc.line));
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            for item in dropped {
                if let Some(path) = item.path {
                    if path.is_dir() {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.to_string_lossy().to_string());
                        self.open_workspace(path);
                        self.set_toast(format!("Opened folder: {name}"), false);
                    } else if path.is_file() {
                        let rel = self
                            .root_path
                            .as_deref()
                            .map(|r| fs_svc::to_rel_slash(r, &path))
                            .unwrap_or_else(|| {
                                path.file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path.to_string_lossy().to_string())
                            });
                        self.open_file(path, rel, None);
                    }
                }
            }
        }

        let is_hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if is_hovering_files {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_files_overlay"),
            ));
            painter.rect_filled(
                screen,
                0.0,
                egui::Color32::from_rgba_unmultiplied(0x00, 0x78, 0xD4, 42),
            );
            painter.rect_stroke(
                screen.shrink(6.0),
                6.0,
                egui::Stroke::new(2.0_f32, Palette::ACCENT),
            );
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop file or folder to open in lightcode",
                egui::FontId::proportional(16.0),
                Palette::TEXT_BRIGHT,
            );
        }
    }

    fn drain_worker_events(&mut self) {
        for ev in self.worker.poll() {
            match ev {
                WorkerEvent::WorkspaceIndexed { root, files } => {
                    if self.root_path.as_ref() == Some(&root) {
                        self.workspace_files = files;
                    }
                }
                WorkerEvent::GitRefreshed { status, log } => {
                    self.git_status = status;
                    self.git_log = log;
                }
                WorkerEvent::SearchFinished {
                    matches,
                    truncated,
                    error,
                } => {
                    self.search_results = matches;
                    self.search_truncated = truncated;
                    self.search_error = error;
                    self.search_collapsed_files.clear();
                }
                WorkerEvent::GitOpFinished {
                    message,
                    is_error,
                    refresh_workspace,
                } => {
                    self.set_toast(message, is_error);
                    if refresh_workspace {
                        self.refresh_workspace();
                    } else {
                        self.request_git_refresh();
                    }
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut open_quick = false;
        let mut open_find = false;
        let mut open_replace = false;
        let mut close_find = false;
        let mut find_refs = false;
        let mut toggle_term = false;
        let mut toggle_sidebar = false;
        let mut close_active = false;
        let mut close_all = false;
        let mut nav_back = false;
        let mut nav_fwd = false;
        let mut save = false;
        let mut toggle_wrap = false;
        let mut switch_panel: Option<SidePanel> = None;

        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            if ctrl && !shift && i.key_pressed(Key::P) {
                open_quick = true;
            }
            if ctrl && !shift && i.key_pressed(Key::F) {
                open_find = true;
            }
            if ctrl && !shift && i.key_pressed(Key::H) {
                open_replace = true;
            }
            if i.key_pressed(Key::Escape) && self.find_open {
                close_find = true;
            }
            if shift && i.key_pressed(Key::F12) {
                find_refs = true;
            }
            if ctrl && (i.key_pressed(Key::Backtick) || i.key_pressed(Key::Quote)) {
                toggle_term = true;
            }
            if ctrl && !shift && i.key_pressed(Key::B) {
                toggle_sidebar = true;
            }
            if ctrl && !shift && i.key_pressed(Key::W) {
                close_active = true;
            }
            if ctrl && shift && i.key_pressed(Key::W) {
                close_all = true;
            }
            if i.modifiers.alt && !ctrl && i.key_pressed(Key::ArrowLeft) {
                nav_back = true;
            }
            if i.modifiers.alt && !ctrl && i.key_pressed(Key::ArrowRight) {
                nav_fwd = true;
            }
            if ctrl && !shift && i.key_pressed(Key::S) {
                save = true;
            }
            if ctrl && shift && i.key_pressed(Key::E) {
                switch_panel = Some(SidePanel::Explorer);
            }
            if ctrl && shift && i.key_pressed(Key::F) {
                switch_panel = Some(SidePanel::Search);
            }
            if ctrl && shift && i.key_pressed(Key::G) {
                switch_panel = Some(SidePanel::Git);
            }
            if i.modifiers.alt && !ctrl && i.key_pressed(Key::Z) {
                toggle_wrap = true;
            }
        });

        if open_find {
            self.find_open = true;
            self.focus_find_input = true;
        }
        if open_replace {
            self.find_open = true;
            self.find_replace_open = true;
            self.focus_find_input = true;
        }
        if close_find {
            self.find_open = false;
            self.find_replace_open = false;
        }
        if find_refs {
            if let Some((path, line, col)) = self.last_cursor_pos.clone() {
                if TsServerClient::is_ts_js_file(&path) {
                    if let Some(root) = self.root_path.clone() {
                        self.ts_server.ensure_started(&root, self.egui_ctx.clone());
                        self.ts_server.request_references(&path, line, col);
                    }
                }
            }
        }
        if open_quick {
            self.quick_open_visible = !self.quick_open_visible;
            if self.quick_open_visible {
                self.quick_open_query.clear();
                self.quick_open_selected = 0;
                self.focus_quick_open = true;
            }
        }
        if toggle_term {
            self.toggle_terminal();
        }
        if toggle_sidebar {
            self.sidebar_open = !self.sidebar_open;
        }
        if close_active && !self.tabs.is_empty() {
            let idx = self.active_tab.min(self.tabs.len() - 1);
            self.close_tab(idx);
        }
        if close_all && !self.tabs.is_empty() {
            self.close_all_tabs();
        }
        if nav_back {
            self.nav_back();
        }
        if nav_fwd {
            self.nav_forward();
        }
        if save {
            self.save_active_tab();
        }
        if toggle_wrap {
            self.toggle_word_wrap();
        }
        if let Some(panel) = switch_panel {
            self.sidebar_open = true;
            self.active_panel = panel;
            if panel == SidePanel::Search {
                self.focus_search_input = true;
            } else if panel == SidePanel::Git {
                self.request_git_refresh();
            }
        }
    }
}

impl eframe::App for LightCodeApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_persisted_state();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events();
        self.poll_file_watcher();
        self.poll_ts_jumps();
        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);

        if self.worker.pending_jobs > 0
            || self.watcher_last_event.is_some()
            || self.ts_pending_sync.is_some()
            || (self.ts_hover_since.is_some() && !self.ts_hover_requested)
        {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(4) {
                self.toast = None;
            }
        }

        TopBottomPanel::bottom("status_bar")
            .exact_height(24.0)
            .frame(
                egui::Frame::none()
                    .fill(Palette::BG_STATUSBAR)
                    .stroke(egui::Stroke::new(1.0_f32, Palette::BORDER))
                    .inner_margin(egui::Margin::symmetric(10.0, 2.0)),
            )
            .show(ctx, |ui| ui::status_bar::draw(self, ui));

        EguiSidePanel::left("activity_bar")
            .exact_width(48.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(Palette::BG_ACTIVITY)
                    .stroke(egui::Stroke::new(1.0_f32, Palette::BORDER))
                    .inner_margin(egui::Margin::symmetric(4.0, 2.0)),
            )
            .show(ctx, |ui| ui::activity_bar::draw(self, ui));

        if self.sidebar_open {
            EguiSidePanel::left("sidebar")
                .default_width(270.0)
                .min_width(180.0)
                .max_width(520.0)
                .resizable(true)
                .frame(
                    egui::Frame::none()
                        .fill(Palette::BG_SIDEBAR)
                        .stroke(egui::Stroke::new(1.0_f32, Palette::BORDER))
                        .inner_margin(egui::Margin::same(8.0)),
                )
                .show(ctx, |ui| {
                    ui.set_max_width(ui.available_width());
                    match self.active_panel {
                        SidePanel::Explorer => ui::explorer::draw(self, ui),
                        SidePanel::Search => ui::search::draw(self, ui),
                        SidePanel::Git => ui::source_control::draw(self, ui),
                    }
                });
        }

        if self.terminal_open {
            let max_h = (ctx.screen_rect().height() * 0.65).max(160.0);
            self.terminal_height = self.terminal_height.clamp(120.0, max_h);
            TopBottomPanel::bottom("terminal_panel")
                .exact_height(self.terminal_height)
                .resizable(false)
                .frame(
                    egui::Frame::none()
                        .fill(Palette::BG_TERMINAL)
                        .inner_margin(egui::Margin::same(0.0)),
                )
                .show(ctx, |ui| ui::terminal::draw(self, ui, max_h));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Palette::BG_EDITOR))
            .show(ctx, |ui| ui::editor::draw(self, ui));

        ui::quick_open::draw(self, ctx);
    }
}

fn normalize_path_key(path: &std::path::Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let stripped = s.strip_prefix("//?/").unwrap_or(&s);
    #[cfg(windows)]
    {
        stripped.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        stripped.to_string()
    }
}
