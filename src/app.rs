use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Align, Key, Layout, RichText, SidePanel as EguiSidePanel, TopBottomPanel};
use serde::{Deserialize, Serialize};

use crate::fs_ops;
use crate::git_ops;
use crate::syntax::SyntaxHighlighter;
use crate::terminal::TerminalSession;
use crate::theme::{self, Palette};
use crate::types::{
    FileEntry, GitStatusSnapshot, OpenTab, SearchMatch, SidePanel, TabContent, ToastMessage,
};
use crate::ui;

#[derive(Default, Serialize, Deserialize)]
struct PersistedState {
    last_folder: Option<String>,
}

pub struct LightCodeApp {
    pub root_path: Option<PathBuf>,
    pub active_panel: SidePanel,
    pub sidebar_open: bool,

    // Explorer
    pub dir_cache: HashMap<PathBuf, Vec<FileEntry>>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub workspace_files: Vec<FileEntry>,

    // Tabs & Editor
    pub tabs: Vec<OpenTab>,
    pub active_tab: usize,
    pub edit_mode: bool,
    pub syntax: SyntaxHighlighter,

    // In-file find (Ctrl+F)
    pub find_bar_open: bool,
    pub find_query: String,
    pub focus_find_input: bool,
    find_cursor_line: usize,

    // Workspace Search
    pub search_query: String,
    pub search_case_sensitive: bool,
    pub search_regex: bool,
    pub search_results: Vec<SearchMatch>,
    pub search_truncated: bool,
    pub search_error: Option<String>,
    pub focus_search_input: bool,

    // Git
    pub git_status: GitStatusSnapshot,
    pub commit_message: String,

    // Quick Open (Ctrl+P)
    pub quick_open_visible: bool,
    pub quick_open_query: String,
    pub quick_open_selected: usize,
    pub focus_quick_open: bool,

    // Terminal (Ctrl+" / Ctrl+`)
    pub terminal_open: bool,
    pub focus_terminal_input: bool,
    pub terminal: TerminalSession,

    // Status toast
    toast: Option<(ToastMessage, Instant)>,
}

impl LightCodeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_folder: Option<PathBuf>) -> Self {
        theme::apply_theme(&cc.egui_ctx);

        let mut app = Self {
            root_path: None,
            active_panel: SidePanel::Explorer,
            sidebar_open: true,
            dir_cache: HashMap::new(),
            expanded_dirs: HashSet::new(),
            workspace_files: Vec::new(),
            tabs: Vec::new(),
            active_tab: 0,
            edit_mode: false,
            syntax: SyntaxHighlighter::new(),
            find_bar_open: false,
            find_query: String::new(),
            focus_find_input: false,
            find_cursor_line: 0,
            search_query: String::new(),
            search_case_sensitive: false,
            search_regex: false,
            search_results: Vec::new(),
            search_truncated: false,
            search_error: None,
            focus_search_input: false,
            git_status: GitStatusSnapshot::default(),
            commit_message: String::new(),
            quick_open_visible: false,
            quick_open_query: String::new(),
            quick_open_selected: 0,
            focus_quick_open: false,
            terminal_open: false,
            focus_terminal_input: false,
            terminal: TerminalSession::new(),
            toast: None,
        };

        let target = initial_folder.or_else(load_last_folder);
        if let Some(dir) = target.filter(|p| p.is_dir()) {
            app.open_workspace(dir);
        }

        app
    }

    pub fn prompt_open_folder(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.open_workspace(folder);
        }
    }

    pub fn open_workspace(&mut self, dir: PathBuf) {
        save_last_folder(&dir);
        self.root_path = Some(dir.clone());
        self.tabs.clear();
        self.active_tab = 0;
        self.edit_mode = false;
        self.dir_cache.clear();
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(dir.clone());
        self.search_results.clear();
        self.search_error = None;
        self.commit_message.clear();

        self.refresh_workspace();

        if self.terminal_open {
            self.terminal.start(&dir);
        }
    }

    pub fn refresh_workspace(&mut self) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let root_children = fs_ops::list_dir_children(&root, &root);
        self.dir_cache.clear();
        self.dir_cache.insert(root.clone(), root_children);

        let expanded_copy: Vec<PathBuf> = self.expanded_dirs.iter().cloned().collect();
        for dir in expanded_copy {
            if dir.is_dir() && dir != root {
                self.dir_cache
                    .insert(dir.clone(), fs_ops::list_dir_children(&root, &dir));
            }
        }

        self.workspace_files = fs_ops::collect_workspace_files(&root);
        self.refresh_git();
    }

    pub fn refresh_git(&mut self) {
        if let Some(root) = &self.root_path {
            self.git_status = git_ops::get_status(root);
        } else {
            self.git_status = GitStatusSnapshot::default();
        }
    }

    pub fn open_file(&mut self, path: PathBuf, rel_path: String, line: Option<usize>) {
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| !t.is_diff() && t.path == path)
        {
            self.active_tab = idx;
            if let Some(ln) = line {
                self.tabs[idx].scroll_to_line = Some(ln);
                if let TabContent::File { highlight_line, .. } = &mut self.tabs[idx].content {
                    *highlight_line = Some(ln);
                }
            }
            return;
        }

        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| rel_path.clone());

        let content = match fs_ops::read_text_file(&path) {
            Ok(text) => TabContent::File {
                original: text.clone(),
                text,
                highlight_line: line,
            },
            Err(err) => TabContent::BinaryOrError(err),
        };

        self.tabs.push(OpenTab {
            title,
            path,
            rel_path,
            content,
            scroll_to_line: line,
        });
        self.active_tab = self.tabs.len() - 1;
    }

    pub fn open_diff(&mut self, rel_path: String, staged: bool, untracked: bool) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let lines = git_ops::get_diff(&root, &rel_path, staged, untracked);
        let abs_path = root.join(&rel_path);
        let title = rel_path
            .rsplit('/')
            .next()
            .unwrap_or(&rel_path)
            .to_string();

        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.is_diff() && t.rel_path == rel_path)
        {
            self.tabs[idx].content = TabContent::Diff { staged, lines };
            self.active_tab = idx;
            return;
        }

        self.tabs.push(OpenTab {
            title,
            path: abs_path,
            rel_path,
            content: TabContent::Diff { staged, lines },
            scroll_to_line: None,
        });
        self.active_tab = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.tabs.remove(idx);
            if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                self.active_tab = self.tabs.len() - 1;
            }
        }
    }

    pub fn save_active_tab(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        let idx = self.active_tab.min(self.tabs.len() - 1);
        let tab = &mut self.tabs[idx];
        if let TabContent::File { text, original, .. } = &mut tab.content {
            match fs_ops::save_text_file(&tab.path, text) {
                Ok(()) => {
                    *original = text.clone();
                    let name = tab.title.clone();
                    self.set_toast(format!("Saved {name}"), false);
                    self.refresh_git();
                }
                Err(err) => self.set_toast(err, true),
            }
        }
    }

    pub fn active_file_rel(&self) -> Option<&str> {
        self.tabs
            .get(self.active_tab)
            .filter(|t| !t.is_diff())
            .map(|t| t.rel_path.as_str())
    }

    pub fn run_workspace_search(&mut self) {
        let Some(root) = self.root_path.clone() else {
            return;
        };
        let (matches, truncated, err) = fs_ops::search_workspace(
            &root,
            &self.search_query,
            self.search_case_sensitive,
            self.search_regex,
        );
        self.search_results = matches;
        self.search_truncated = truncated;
        self.search_error = err;
    }

    pub fn jump_to_next_in_file(&mut self) {
        if self.tabs.is_empty() || self.find_query.is_empty() {
            return;
        }
        let needle = self.find_query.to_lowercase();
        let active_idx = self.active_tab.min(self.tabs.len() - 1);
        let tab = &mut self.tabs[active_idx];
        if let TabContent::File {
            text,
            highlight_line,
            ..
        } = &mut tab.content
        {
            let lines: Vec<&str> = text.split('\n').collect();
            let total = lines.len();
            if total == 0 {
                return;
            }
            for offset in 1..=total {
                let idx = (self.find_cursor_line + offset) % total;
                if lines[idx].to_lowercase().contains(&needle) {
                    self.find_cursor_line = idx;
                    *highlight_line = Some(idx + 1);
                    tab.scroll_to_line = Some(idx + 1);
                    break;
                }
            }
        }
    }

    pub fn toggle_terminal(&mut self) {
        self.terminal_open = !self.terminal_open;
        if self.terminal_open {
            if !self.terminal.running {
                let cwd = self
                    .root_path
                    .clone()
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                self.terminal.start(&cwd);
            }
            self.focus_terminal_input = true;
        }
    }

    pub fn git_stage(&mut self, rel: &str) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_ops::stage_file(&root, rel) {
                self.set_toast(e, true);
            }
            self.refresh_git();
        }
    }

    pub fn git_stage_all(&mut self) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_ops::stage_all(&root) {
                self.set_toast(e, true);
            }
            self.refresh_git();
        }
    }

    pub fn git_unstage(&mut self, rel: &str) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_ops::unstage_file(&root, rel) {
                self.set_toast(e, true);
            }
            self.refresh_git();
        }
    }

    pub fn git_unstage_all(&mut self) {
        if let Some(root) = self.root_path.clone() {
            if let Err(e) = git_ops::unstage_all(&root) {
                self.set_toast(e, true);
            }
            self.refresh_git();
        }
    }

    pub fn git_discard(&mut self, rel: &str, untracked: bool) {
        if let Some(root) = self.root_path.clone() {
            match git_ops::discard_file(&root, rel, untracked) {
                Ok(()) => self.set_toast(format!("Discarded {rel}"), false),
                Err(e) => self.set_toast(e, true),
            }
            self.refresh_workspace();
        }
    }

    pub fn git_commit(&mut self) {
        if let Some(root) = self.root_path.clone() {
            let msg = self.commit_message.clone();
            match git_ops::commit(&root, &msg) {
                Ok(_) => {
                    self.commit_message.clear();
                    self.set_toast("Committed changes.".to_string(), false);
                    self.refresh_git();
                }
                Err(e) => self.set_toast(e, true),
            }
        }
    }

    pub fn git_push(&mut self) {
        if let Some(root) = self.root_path.clone() {
            match git_ops::push(&root) {
                Ok(_) => {
                    self.set_toast("Pushed successfully.".to_string(), false);
                    self.refresh_git();
                }
                Err(e) => self.set_toast(e, true),
            }
        }
    }

    pub fn git_pull(&mut self) {
        if let Some(root) = self.root_path.clone() {
            match git_ops::pull(&root) {
                Ok(_) => {
                    self.set_toast("Pulled successfully.".to_string(), false);
                    self.refresh_workspace();
                }
                Err(e) => self.set_toast(e, true),
            }
        }
    }

    fn set_toast(&mut self, text: String, is_error: bool) {
        self.toast = Some((ToastMessage { text, is_error }, Instant::now()));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut open_quick = false;
        let mut toggle_term = false;
        let mut toggle_find = false;
        let mut save = false;
        let mut open_search = false;

        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            if ctrl && i.key_pressed(Key::P) {
                open_quick = true;
            }
            // Support Turkish Q `"` (Backquote physical key) and US `"` / `` ` ``.
            if ctrl && (i.key_pressed(Key::Backtick) || i.key_pressed(Key::Quote)) {
                toggle_term = true;
            }
            if ctrl && i.key_pressed(Key::F) && !i.modifiers.shift {
                toggle_find = true;
            }
            if ctrl && i.modifiers.shift && i.key_pressed(Key::F) {
                open_search = true;
            }
            if ctrl && i.key_pressed(Key::S) {
                save = true;
            }
        });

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
        if toggle_find {
            self.find_bar_open = true;
            self.focus_find_input = true;
        }
        if open_search {
            self.sidebar_open = true;
            self.active_panel = SidePanel::Search;
            self.focus_search_input = true;
        }
        if save {
            self.save_active_tab();
        }
    }
}

impl eframe::App for LightCodeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);

        // Keep terminal output updating smoothly while visible.
        if self.terminal_open {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        // Expire toast after 4 seconds.
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(4) {
                self.toast = None;
            }
        }

        // Bottom Status Bar
        TopBottomPanel::bottom("status_bar")
            .exact_height(24.0)
            .frame(egui::Frame::none().fill(Palette::BG_STATUSBAR).inner_margin(egui::Margin::symmetric(10.0, 2.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let branch_text = if self.git_status.is_repo {
                        format!(
                            "git: {}  ↑{} ↓{}",
                            self.git_status.branch, self.git_status.ahead, self.git_status.behind
                        )
                    } else {
                        "lightcode".to_string()
                    };
                    ui.label(RichText::new(branch_text).size(11.5).color(Palette::TEXT_BRIGHT));

                    if let Some((toast, _)) = &self.toast {
                        ui.separator();
                        let color = if toast.is_error {
                            Color32_ERR
                        } else {
                            Palette::TEXT_BRIGHT
                        };
                        ui.label(RichText::new(&toast.text).size(11.5).color(color));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Ctrl+P: Open  |  Ctrl+\": Terminal  |  Ctrl+Shift+F: Search")
                                .size(11.0)
                                .color(egui::Color32::from_rgb(0xE8, 0xF4, 0xFF)),
                        );
                    });
                });
            });

        // Left Activity Bar
        EguiSidePanel::left("activity_bar")
            .exact_width(48.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(Palette::BG_ACTIVITY).inner_margin(egui::Margin::symmetric(4.0, 2.0)))
            .show(ctx, |ui| {
                ui::sidebar::draw_activity_bar(self, ui);
            });

        // Left Sidebar Panel
        if self.sidebar_open {
            EguiSidePanel::left("sidebar")
                .default_width(270.0)
                .min_width(180.0)
                .max_width(520.0)
                .resizable(true)
                .frame(egui::Frame::none().fill(Palette::BG_SIDEBAR).inner_margin(egui::Margin::same(8.0)))
                .show(ctx, |ui| {
                    ui::sidebar::draw_sidebar(self, ui);
                });
        }

        // Bottom Collapsible Terminal Panel
        if self.terminal_open {
            TopBottomPanel::bottom("terminal_panel")
                .default_height(210.0)
                .min_height(100.0)
                .max_height(460.0)
                .resizable(true)
                .frame(egui::Frame::none().fill(Palette::BG_TERMINAL).inner_margin(egui::Margin::same(8.0)))
                .show(ctx, |ui| {
                    ui::terminal_ui::draw_terminal(self, ui);
                });
        }

        // Main Editor / Diff Area
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Palette::BG_EDITOR))
            .show(ctx, |ui| {
                ui::editor::draw_editor(self, ui);
            });

        // Quick Open Modal (Ctrl+P)
        ui::quick_open::draw_quick_open(self, ctx);
    }
}

const Color32_ERR: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xD0, 0xD0);

fn state_file_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| PathBuf::from(appdata).join("lightcode").join("state.json"))
}

fn load_last_folder() -> Option<PathBuf> {
    let path = state_file_path()?;
    let data = std::fs::read_to_string(path).ok()?;
    let parsed: PersistedState = serde_json::from_str(&data).ok()?;
    parsed.last_folder.map(PathBuf::from)
}

fn save_last_folder(dir: &PathBuf) {
    if let Some(path) = state_file_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let state = PersistedState {
            last_folder: Some(dir.to_string_lossy().to_string()),
        };
        if let Ok(json) = serde_json::to_string_pretty(&state) {
            let _ = std::fs::write(path, json);
        }
    }
}
