use std::collections::HashMap;
use std::path::Path;

use egui::{Align, Button, Color32, Layout, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::app::LightCodeApp;
use crate::fs_ops;
use crate::theme::Palette;
use crate::types::{GitChangeKind, SidePanel};

pub fn draw_activity_bar(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(6.0);
        let total_changes = app.git_status.staged.len()
            + app.git_status.unstaged.len()
            + app.git_status.untracked.len();

        if activity_button(ui, "EX", "Explorer (Files)", app.sidebar_open && app.active_panel == SidePanel::Explorer, 0) {
            toggle_panel(app, SidePanel::Explorer);
        }
        ui.add_space(4.0);
        if activity_button(ui, "SR", "Search in Files", app.sidebar_open && app.active_panel == SidePanel::Search, 0) {
            toggle_panel(app, SidePanel::Search);
            if app.sidebar_open && app.active_panel == SidePanel::Search {
                app.focus_search_input = true;
            }
        }
        ui.add_space(4.0);
        if activity_button(ui, "GT", "Source Control (Git)", app.sidebar_open && app.active_panel == SidePanel::Git, total_changes) {
            toggle_panel(app, SidePanel::Git);
            if app.sidebar_open && app.active_panel == SidePanel::Git {
                app.refresh_git();
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            ui.add_space(6.0);
            if activity_button(ui, ">_", "Toggle Terminal (Ctrl+\")", app.terminal_open, 0) {
                app.toggle_terminal();
            }
            ui.add_space(4.0);
            if activity_button(ui, "OF", "Open Folder", false, 0) {
                app.prompt_open_folder();
            }
        });
    });
}

fn toggle_panel(app: &mut LightCodeApp, panel: SidePanel) {
    if app.sidebar_open && app.active_panel == panel {
        app.sidebar_open = false;
    } else {
        app.sidebar_open = true;
        app.active_panel = panel;
    }
}

fn activity_button(ui: &mut Ui, label: &str, tooltip: &str, active: bool, badge: usize) -> bool {
    let size = Vec2::new(36.0, 36.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if active {
        Palette::BG_HOVER
    } else if resp.hovered() {
        Color32::from_rgb(0x3E, 0x3E, 0x3E)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 4.0, bg);
    if active {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() - 4.0, rect.top() + 4.0),
            Vec2::new(2.5, rect.height() - 8.0),
        );
        ui.painter().rect_filled(bar, 1.0, Palette::ACCENT);
    }
    let text_color = if active || resp.hovered() {
        Palette::TEXT_BRIGHT
    } else {
        Palette::TEXT_MUTED
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::monospace(12.5),
        text_color,
    );

    if badge > 0 {
        let badge_text = if badge > 99 { "99+".to_string() } else { badge.to_string() };
        let center = egui::pos2(rect.right() - 7.0, rect.bottom() - 8.0);
        ui.painter().circle_filled(center, 8.0, Palette::ACCENT);
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            badge_text,
            egui::FontId::proportional(9.5),
            Palette::TEXT_BRIGHT,
        );
    }

    resp.on_hover_text(tooltip).clicked()
}

pub fn draw_sidebar(app: &mut LightCodeApp, ui: &mut Ui) {
    match app.active_panel {
        SidePanel::Explorer => draw_explorer(app, ui),
        SidePanel::Search => draw_search(app, ui),
        SidePanel::Git => draw_git(app, ui),
    }
}

fn draw_explorer(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("EXPLORER").size(11.0).strong().color(Palette::TEXT_MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Refresh").clicked() {
                app.refresh_workspace();
            }
            if ui.small_button("Open").clicked() {
                app.prompt_open_folder();
            }
        });
    });
    ui.separator();

    let Some(root) = app.root_path.clone() else {
        ui.add_space(16.0);
        ui.label(RichText::new("No folder opened.").color(Palette::TEXT_MUTED));
        ui.add_space(8.0);
        if ui
            .add(Button::new(RichText::new("Open Folder").color(Palette::TEXT_BRIGHT)).fill(Palette::ACCENT))
            .clicked()
        {
            app.prompt_open_folder();
        }
        return;
    };

    let folder_name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_uppercase())
        .unwrap_or_else(|| root.display().to_string());
    ui.label(RichText::new(folder_name).size(11.5).strong().color(Palette::TEXT_BRIGHT));
    ui.add_space(2.0);

    let git_badges = build_git_badge_map(app);
    let mut clicked_file: Option<(std::path::PathBuf, String)> = None;
    let mut toggle_dir: Option<std::path::PathBuf> = None;

    ScrollArea::vertical()
        .id_salt("explorer_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_tree_level(
                ui,
                &root,
                &root,
                0,
                &app.expanded_dirs,
                &app.dir_cache,
                &git_badges,
                app.active_file_rel(),
                &mut clicked_file,
                &mut toggle_dir,
            );
        });

    if let Some(dir) = toggle_dir {
        if app.expanded_dirs.contains(&dir) {
            app.expanded_dirs.remove(&dir);
        } else {
            if !app.dir_cache.contains_key(&dir) {
                let children = fs_ops::list_dir_children(&root, &dir);
                app.dir_cache.insert(dir.clone(), children);
            }
            app.expanded_dirs.insert(dir);
        }
    }

    if let Some((path, rel)) = clicked_file {
        app.open_file(path, rel, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tree_level(
    ui: &mut Ui,
    root: &Path,
    dir: &Path,
    depth: usize,
    expanded: &std::collections::HashSet<std::path::PathBuf>,
    cache: &HashMap<std::path::PathBuf, Vec<crate::types::FileEntry>>,
    git_badges: &HashMap<String, GitChangeKind>,
    active_rel: Option<&str>,
    clicked_file: &mut Option<(std::path::PathBuf, String)>,
    toggle_dir: &mut Option<std::path::PathBuf>,
) {
    let Some(entries) = cache.get(dir) else {
        return;
    };
    let indent = (depth as f32) * 12.0;

    for entry in entries {
        let is_expanded = expanded.contains(&entry.path);
        let is_active = !entry.is_dir && active_rel == Some(entry.rel_path.as_str());
        let badge = git_badges.get(&entry.rel_path).copied();

        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(120.0), 21.0),
            Sense::click(),
        );

        let bg = if is_active {
            Palette::BG_SELECTED
        } else if resp.hovered() {
            Palette::BG_HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 2.0, bg);

        let prefix = if entry.is_dir {
            if is_expanded { "v " } else { "> " }
        } else {
            "  "
        };
        let label = format!("{prefix}{}", entry.name);
        let text_color = match badge {
            Some(k) => git_color(k),
            None if is_active => Palette::TEXT_BRIGHT,
            None if entry.is_dir => Palette::TEXT,
            None => Palette::TEXT,
        };

        ui.painter().text(
            egui::pos2(rect.left() + 6.0 + indent, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::monospace(12.5),
            text_color,
        );

        if let Some(kind) = badge {
            ui.painter().text(
                egui::pos2(rect.right() - 8.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                kind.badge(),
                egui::FontId::monospace(11.0),
                git_color(kind),
            );
        }

        if resp.clicked() {
            if entry.is_dir {
                *toggle_dir = Some(entry.path.clone());
            } else {
                *clicked_file = Some((entry.path.clone(), entry.rel_path.clone()));
            }
        }

        if entry.is_dir && is_expanded {
            draw_tree_level(
                ui,
                root,
                &entry.path,
                depth + 1,
                expanded,
                cache,
                git_badges,
                active_rel,
                clicked_file,
                toggle_dir,
            );
        }
    }
}

fn draw_search(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.label(RichText::new("SEARCH").size(11.0).strong().color(Palette::TEXT_MUTED));
    ui.separator();

    let mut trigger_search = false;
    ui.horizontal(|ui| {
        let resp = ui.add(
            TextEdit::singleline(&mut app.search_query)
                .hint_text("Search in workspace...")
                .desired_width(ui.available_width() - 58.0),
        );
        if app.focus_search_input {
            resp.request_focus();
            app.focus_search_input = false;
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger_search = true;
        }
        if ui.small_button("Find").clicked() {
            trigger_search = true;
        }
    });

    ui.horizontal(|ui| {
        if ui.checkbox(&mut app.search_case_sensitive, "Aa").changed() && !app.search_query.is_empty() {
            trigger_search = true;
        }
        if ui.checkbox(&mut app.search_regex, ".*").changed() && !app.search_query.is_empty() {
            trigger_search = true;
        }
        if ui.small_button("Clear").clicked() {
            app.search_query.clear();
            app.search_results.clear();
            app.search_truncated = false;
            app.search_error = None;
        }
    });

    if trigger_search {
        app.run_workspace_search();
    }

    if let Some(err) = &app.search_error {
        ui.label(RichText::new(err).size(11.5).color(Palette::ERROR));
    } else if !app.search_results.is_empty() {
        let suffix = if app.search_truncated { " (capped)" } else { "" };
        ui.label(
            RichText::new(format!("{} results{suffix}", app.search_results.len()))
                .size(11.0)
                .color(Palette::TEXT_MUTED),
        );
    }

    ui.add_space(4.0);
    let mut jump: Option<(std::path::PathBuf, String, usize)> = None;

    ScrollArea::vertical()
        .id_salt("search_results_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for m in &app.search_results {
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width().max(120.0), 36.0),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 3.0, Palette::BG_HOVER);
                }
                let header = format!("{}:{}", m.rel_path, m.line_number);
                ui.painter().text(
                    egui::pos2(rect.left() + 6.0, rect.top() + 9.0),
                    egui::Align2::LEFT_CENTER,
                    header,
                    egui::FontId::monospace(11.0),
                    Palette::ACCENT_HOVER,
                );
                let preview = m.line_text.trim();
                let preview_short: String = preview.chars().take(42).collect();
                ui.painter().text(
                    egui::pos2(rect.left() + 6.0, rect.top() + 25.0),
                    egui::Align2::LEFT_CENTER,
                    preview_short,
                    egui::FontId::monospace(11.5),
                    Palette::TEXT,
                );
                if resp.on_hover_text(preview).clicked() {
                    jump = Some((m.path.clone(), m.rel_path.clone(), m.line_number));
                }
            }
        });

    if let Some((path, rel, line)) = jump {
        app.open_file(path, rel, Some(line));
    }
}

fn draw_git(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("SOURCE CONTROL").size(11.0).strong().color(Palette::TEXT_MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Refresh").clicked() {
                app.refresh_git();
            }
            if ui.small_button("Push").clicked() {
                app.git_push();
            }
            if ui.small_button("Pull").clicked() {
                app.git_pull();
            }
        });
    });
    ui.separator();

    if !app.git_status.is_repo {
        ui.add_space(12.0);
        ui.label(RichText::new("Not a Git repository.").color(Palette::TEXT_MUTED));
        return;
    }

    // Branch summary
    let ahead_behind = if app.git_status.ahead > 0 || app.git_status.behind > 0 {
        format!("  ↑{} ↓{}", app.git_status.ahead, app.git_status.behind)
    } else {
        String::new()
    };
    ui.label(
        RichText::new(format!("Branch: {}{}", app.git_status.branch, ahead_behind))
            .size(11.5)
            .color(Palette::TEXT_BRIGHT),
    );
    ui.add_space(4.0);

    // Commit box
    ui.add(
        TextEdit::multiline(&mut app.commit_message)
            .hint_text("Commit message...")
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(3.0);
    let can_commit = !app.commit_message.trim().is_empty() && !app.git_status.staged.is_empty();
    let commit_btn = Button::new(RichText::new("Commit").color(Palette::TEXT_BRIGHT))
        .fill(if can_commit { Palette::ACCENT } else { Palette::BG_INPUT })
        .min_size(Vec2::new(ui.available_width(), 26.0));
    if ui.add_enabled(can_commit, commit_btn).clicked() {
        app.git_commit();
    }

    ui.add_space(8.0);

    let staged = app.git_status.staged.clone();
    let unstaged = app.git_status.unstaged.clone();
    let untracked = app.git_status.untracked.clone();

    let mut action: Option<GitAction> = None;

    ScrollArea::vertical()
        .id_salt("git_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Staged section
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("STAGED CHANGES ({})", staged.len()))
                        .size(11.0)
                        .strong()
                        .color(Palette::TEXT_MUTED),
                );
                if !staged.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("- All").clicked() {
                            action = Some(GitAction::UnstageAll);
                        }
                    });
                }
            });
            for entry in &staged {
                draw_git_row(ui, entry, false, &mut action);
            }

            ui.add_space(8.0);

            // Unstaged changes section
            let total_working = unstaged.len() + untracked.len();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("CHANGES ({total_working})"))
                        .size(11.0)
                        .strong()
                        .color(Palette::TEXT_MUTED),
                );
                if total_working > 0 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("+ All").clicked() {
                            action = Some(GitAction::StageAll);
                        }
                    });
                }
            });
            for entry in &unstaged {
                draw_git_row(ui, entry, false, &mut action);
            }
            for entry in &untracked {
                draw_git_row(ui, entry, true, &mut action);
            }

            if staged.is_empty() && total_working == 0 {
                ui.add_space(10.0);
                ui.label(RichText::new("Working tree clean.").color(Palette::SUCCESS).size(12.0));
            }
        });

    if let Some(act) = action {
        match act {
            GitAction::OpenDiff { rel, staged, untracked } => app.open_diff(rel, staged, untracked),
            GitAction::Stage(rel) => app.git_stage(&rel),
            GitAction::StageAll => app.git_stage_all(),
            GitAction::Unstage(rel) => app.git_unstage(&rel),
            GitAction::UnstageAll => app.git_unstage_all(),
            GitAction::Discard { rel, untracked } => app.git_discard(&rel, untracked),
        }
    }
}

enum GitAction {
    OpenDiff {
        rel: String,
        staged: bool,
        untracked: bool,
    },
    Stage(String),
    StageAll,
    Unstage(String),
    UnstageAll,
    Discard {
        rel: String,
        untracked: bool,
    },
}

fn draw_git_row(
    ui: &mut Ui,
    entry: &crate::types::GitFileEntry,
    untracked: bool,
    action: &mut Option<GitAction>,
) {
    let filename = entry.rel_path.rsplit('/').next().unwrap_or(&entry.rel_path);
    ui.horizontal(|ui| {
        let resp = ui.add(
            Button::new(RichText::new(filename).monospace().size(12.0).color(git_color(entry.kind)))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE),
        );
        if resp.on_hover_text(&entry.rel_path).clicked() {
            *action = Some(GitAction::OpenDiff {
                rel: entry.rel_path.clone(),
                staged: entry.staged,
                untracked,
            });
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(entry.kind.badge())
                    .monospace()
                    .size(11.0)
                    .color(git_color(entry.kind)),
            );
            if entry.staged {
                if ui.small_button("-").on_hover_text("Unstage").clicked() {
                    *action = Some(GitAction::Unstage(entry.rel_path.clone()));
                }
            } else {
                if ui.small_button("+").on_hover_text("Stage").clicked() {
                    *action = Some(GitAction::Stage(entry.rel_path.clone()));
                }
                if ui.small_button("x").on_hover_text("Discard changes").clicked() {
                    *action = Some(GitAction::Discard {
                        rel: entry.rel_path.clone(),
                        untracked,
                    });
                }
            }
        });
    });
}

fn build_git_badge_map(app: &LightCodeApp) -> HashMap<String, GitChangeKind> {
    let mut map = HashMap::new();
    for e in &app.git_status.staged {
        map.insert(e.rel_path.clone(), e.kind);
    }
    for e in &app.git_status.unstaged {
        map.insert(e.rel_path.clone(), e.kind);
    }
    for e in &app.git_status.untracked {
        map.insert(e.rel_path.clone(), e.kind);
    }
    map
}

fn git_color(kind: GitChangeKind) -> Color32 {
    match kind {
        GitChangeKind::Modified => Palette::GIT_MODIFIED,
        GitChangeKind::Added => Palette::GIT_ADDED,
        GitChangeKind::Deleted => Palette::GIT_DELETED,
        GitChangeKind::Renamed => Palette::GIT_RENAMED,
        GitChangeKind::Untracked => Palette::GIT_UNTRACKED,
        GitChangeKind::Conflict => Palette::ERROR,
    }
}
