use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use egui::{Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, RichText, Rounding, ScrollArea, Sense, TextEdit, Ui, Vec2};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::model::{ExplorerPrompt, FileEntry, GitChangeKind};
use crate::services::fs as fs_svc;
use crate::theme::Palette;
use crate::ui::{icons, widgets};

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
    let panel_w = ui.available_width().max(140.0);

    let Some(root) = app.root_path.clone() else {
        ui.add_space(16.0);
        ui.label(RichText::new("No folder opened.").size(12.0).color(Palette::TEXT_MUTED));
        ui.add_space(10.0);
        if widgets::primary_btn(ui, "Open Folder", (panel_w - 4.0).min(180.0), 28.0, true) {
            app.prompt_open_folder();
        }
        return;
    };

    let target_dir = app
        .selected_dir
        .clone()
        .filter(|p| p.is_dir() && p.starts_with(&root))
        .unwrap_or_else(|| root.clone());

    let folder_name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string());

    // Workspace root row + 4 ghost action icons
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(panel_w, 24.0), Sense::hover());
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hdr_rect), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let root_expanded = app.expanded_dirs.contains(&root);
            let (chev_rect, chev_resp) = ui.allocate_exact_size(Vec2::new(14.0, 22.0), Sense::click());
            let chev_resp = chev_resp.on_hover_cursor(CursorIcon::PointingHand);
            icons::draw_chevron(ui.painter(), chev_rect.center(), root_expanded, Palette::TEXT_MUTED);
            if chev_resp.clicked() {
                if root_expanded {
                    app.expanded_dirs.remove(&root);
                } else {
                    app.expanded_dirs.insert(root.clone());
                }
            }

            let name_w = (panel_w - 114.0).max(40.0);
            let (name_rect, name_resp) = ui.allocate_exact_size(Vec2::new(name_w, 22.0), Sense::click());
            let name_resp = name_resp.on_hover_cursor(CursorIcon::PointingHand);
            widgets::draw_clipped_text(
                ui,
                name_rect,
                egui::pos2(name_rect.left() + 2.0, name_rect.center().y),
                Align2::LEFT_CENTER,
                &folder_name,
                FontId::proportional(12.2),
                Palette::TEXT_BRIGHT,
            );
            if name_resp.clicked() {
                app.selected_dir = Some(root.clone());
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if widgets::ghost_icon_btn(ui, ph::ARROWS_IN_LINE_VERTICAL, "Collapse Folders", 22.0, 14.5) {
                    app.collapse_all_folders();
                }
                if widgets::ghost_icon_btn(ui, ph::ARROW_CLOCKWISE, "Refresh Explorer", 22.0, 14.0) {
                    app.refresh_workspace();
                }
                if widgets::ghost_icon_btn(ui, ph::FOLDER_PLUS, "New Folder", 22.0, 15.0) {
                    app.begin_explorer_new_folder(target_dir.clone());
                }
                if widgets::ghost_icon_btn(ui, ph::FILE_PLUS, "New File", 22.0, 15.0) {
                    app.begin_explorer_new_file(target_dir);
                }
            });
        });
    });

    // Inline creation / rename prompt
    if app.explorer_prompt.is_some() {
        let hint = match &app.explorer_prompt {
            Some(ExplorerPrompt::NewFile { .. }) => "New file name (Enter)",
            Some(ExplorerPrompt::NewFolder { .. }) => "New folder name (Enter)",
            Some(ExplorerPrompt::Rename { .. }) => "New name (Enter)",
            None => "",
        };
        let mut submit = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let resp = ui.add(
                TextEdit::singleline(&mut app.explorer_prompt_input)
                    .hint_text(hint)
                    .desired_width((panel_w - 30.0).max(60.0)),
            );
            if app.focus_explorer_prompt {
                resp.request_focus();
                app.focus_explorer_prompt = false;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            } else if (resp.lost_focus() || resp.has_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                submit = true;
            }
            if widgets::ghost_icon_btn(ui, ph::X, "Cancel (Esc)", 20.0, 12.5) {
                cancel = true;
            }
        });
        if cancel {
            app.explorer_prompt = None;
            app.explorer_prompt_input.clear();
        } else if submit {
            app.submit_explorer_prompt();
        }
    }

    ui.add_space(2.0);

    let git_badges = build_git_badge_map(app);
    let mut clicked_file: Option<(PathBuf, String)> = None;
    let mut toggle_dir: Option<PathBuf> = None;
    let mut ctx_action: Option<CtxAction> = None;
    let selected_dir = app.selected_dir.clone();

    if app.expanded_dirs.contains(&root) {
        ScrollArea::vertical()
            .id_salt("explorer_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(panel_w);
                draw_tree_level(
                    ui,
                    &root,
                    &root,
                    0,
                    panel_w,
                    &app.expanded_dirs,
                    selected_dir.as_deref(),
                    &app.dir_cache,
                    &git_badges,
                    app.active_file_rel(),
                    &mut clicked_file,
                    &mut toggle_dir,
                    &mut ctx_action,
                );
            });
    }

    if let Some(dir) = toggle_dir {
        app.selected_dir = Some(dir.clone());
        if app.expanded_dirs.contains(&dir) {
            app.expanded_dirs.remove(&dir);
        } else {
            if !app.dir_cache.contains_key(&dir) {
                let children = fs_svc::list_dir_children(&root, &dir);
                app.dir_cache.insert(dir.clone(), children);
            }
            app.expanded_dirs.insert(dir);
        }
    }

    if let Some((path, rel)) = clicked_file {
        if let Some(parent) = path.parent() {
            app.selected_dir = Some(parent.to_path_buf());
        }
        app.open_file(path, rel, None);
    }

    if let Some(act) = ctx_action {
        match act {
            CtxAction::NewFile(dir) => app.begin_explorer_new_file(dir),
            CtxAction::NewFolder(dir) => app.begin_explorer_new_folder(dir),
            CtxAction::Rename(path, name) => app.begin_explorer_rename(path, name),
            CtxAction::Delete(path, is_dir) => app.delete_explorer_entry(path, is_dir),
            CtxAction::Reveal(path) => fs_svc::reveal_in_explorer(&path),
            CtxAction::CopyPath(path) => ui.ctx().copy_text(path.to_string_lossy().to_string()),
        }
    }
}

enum CtxAction {
    NewFile(PathBuf),
    NewFolder(PathBuf),
    Rename(PathBuf, String),
    Delete(PathBuf, bool),
    Reveal(PathBuf),
    CopyPath(PathBuf),
}

#[allow(clippy::too_many_arguments)]
fn draw_tree_level(
    ui: &mut Ui,
    root: &Path,
    dir: &Path,
    depth: usize,
    row_w: f32,
    expanded: &HashSet<PathBuf>,
    selected_dir: Option<&Path>,
    cache: &HashMap<PathBuf, Vec<FileEntry>>,
    git_badges: &HashMap<String, GitChangeKind>,
    active_rel: Option<&str>,
    clicked_file: &mut Option<(PathBuf, String)>,
    toggle_dir: &mut Option<PathBuf>,
    ctx_action: &mut Option<CtxAction>,
) {
    let Some(entries) = cache.get(dir) else {
        return;
    };
    let indent = (depth as f32) * 12.0;

    for entry in entries {
        let is_expanded = expanded.contains(&entry.path);
        let is_active = if entry.is_dir {
            selected_dir == Some(entry.path.as_path())
        } else {
            active_rel == Some(entry.rel_path.as_str())
        };
        let badge = git_badges.get(&entry.rel_path).copied();

        let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let bg = if is_active && !entry.is_dir {
            Palette::BG_SELECTED
        } else if is_active && entry.is_dir {
            Color32::from_rgb(0x28, 0x2C, 0x30)
        } else if resp.hovered() {
            Palette::BG_HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, Rounding::same(3.0), bg);

        let base_x = rect.left() + 6.0 + indent;
        if entry.is_dir {
            icons::draw_chevron(
                ui.painter(),
                egui::pos2(base_x + 4.0, rect.center().y),
                is_expanded,
                Palette::TEXT_MUTED,
            );
            let icon_rect = Rect::from_center_size(
                egui::pos2(base_x + 19.0, rect.center().y),
                Vec2::splat(15.0),
            );
            icons::draw_folder_icon(ui.painter(), icon_rect, &entry.name, is_expanded);
        } else {
            let icon_rect = Rect::from_center_size(
                egui::pos2(base_x + 19.0, rect.center().y),
                Vec2::splat(15.0),
            );
            icons::draw_file_icon(ui.painter(), icon_rect, &entry.name);
        }

        let text_color = match badge {
            Some(k) => widgets::git_color(k),
            None if is_active && !entry.is_dir => Palette::TEXT_BRIGHT,
            None if icons::is_dimmed_entry(&entry.name) => Palette::TEXT_MUTED,
            None => Palette::TEXT,
        };
        let right_reserve = if badge.is_some() { 22.0 } else { 8.0 };
        let text_clip = Rect::from_min_max(
            egui::pos2(base_x + 31.0, rect.top()),
            egui::pos2((rect.right() - right_reserve).max(base_x + 35.0), rect.bottom()),
        );
        widgets::draw_clipped_text(
            ui,
            text_clip,
            egui::pos2(base_x + 31.0, rect.center().y),
            Align2::LEFT_CENTER,
            &entry.name,
            FontId::proportional(12.6),
            text_color,
        );

        if let Some(kind) = badge {
            ui.painter().text(
                egui::pos2(rect.right() - 8.0, rect.center().y),
                Align2::RIGHT_CENTER,
                kind.badge(),
                FontId::monospace(11.0),
                widgets::git_color(kind),
            );
        }

        if resp.clicked() {
            if entry.is_dir {
                *toggle_dir = Some(entry.path.clone());
            } else {
                *clicked_file = Some((entry.path.clone(), entry.rel_path.clone()));
            }
        }

        resp.context_menu(|ui| {
            if entry.is_dir {
                if ui.button("New File...").clicked() {
                    *ctx_action = Some(CtxAction::NewFile(entry.path.clone()));
                    ui.close_menu();
                }
                if ui.button("New Folder...").clicked() {
                    *ctx_action = Some(CtxAction::NewFolder(entry.path.clone()));
                    ui.close_menu();
                }
                ui.separator();
            }
            if ui.button("Rename...").clicked() {
                *ctx_action = Some(CtxAction::Rename(entry.path.clone(), entry.name.clone()));
                ui.close_menu();
            }
            if ui.button("Delete").clicked() {
                *ctx_action = Some(CtxAction::Delete(entry.path.clone(), entry.is_dir));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Reveal in File Explorer").clicked() {
                *ctx_action = Some(CtxAction::Reveal(entry.path.clone()));
                ui.close_menu();
            }
            if ui.button("Copy Path").clicked() {
                *ctx_action = Some(CtxAction::CopyPath(entry.path.clone()));
                ui.close_menu();
            }
        });

        if entry.is_dir && is_expanded {
            draw_tree_level(
                ui,
                root,
                &entry.path,
                depth + 1,
                row_w,
                expanded,
                selected_dir,
                cache,
                git_badges,
                active_rel,
                clicked_file,
                toggle_dir,
                ctx_action,
            );
        }
    }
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
