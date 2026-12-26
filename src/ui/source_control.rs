use egui::{
    Align, Align2, Color32, FontId, Layout, Rect, RichText, Rounding, ScrollArea, Sense, Stroke,
    TextEdit, Ui, Vec2,
};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::model::GitFileEntry;
use crate::theme::Palette;
use crate::ui::{icons, widgets};

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
    let panel_w = ui.available_width().max(140.0);

    ui.horizontal(|ui| {
        ui.label(RichText::new("Source Control").size(12.0).color(Palette::TEXT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.menu_button(ph::DOTS_THREE, |ui| {
                if ui.button("Pull").clicked() {
                    app.git_pull();
                    ui.close_menu();
                }
                if ui.button("Push").clicked() {
                    app.git_push();
                    ui.close_menu();
                }
                if ui.button("Fetch").clicked() {
                    app.git_fetch();
                    ui.close_menu();
                }
                if ui.button("Sync (Pull + Push)").clicked() {
                    app.git_sync();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Stage All Changes").clicked() {
                    app.git_stage_all();
                    ui.close_menu();
                }
                if ui.button("Unstage All Changes").clicked() {
                    app.git_unstage_all();
                    ui.close_menu();
                }
            });
            if widgets::ghost_icon_btn(ui, ph::ARROW_CLOCKWISE, "Refresh", 22.0, 14.0) {
                app.request_git_refresh();
            }
        });
    });
    ui.add_space(2.0);
    widgets::hairline(ui);
    ui.add_space(4.0);

    if !app.git_status.is_repo {
        ui.add_space(12.0);
        ui.label(RichText::new("Not a Git repository.").size(12.0).color(Palette::TEXT_MUTED));
        return;
    }

    let mut action: Option<GitAction> = None;
    let total_h = ui.available_height();
    let changes_h = if app.git_graph_open {
        (total_h * 0.50).max(165.0)
    } else {
        total_h - 32.0
    };

    // --- Changes section ---
    ui.horizontal(|ui| {
        let (cr, cresp) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::click());
        let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
        icons::draw_chevron(ui.painter(), cr.center(), app.git_changes_open, Palette::TEXT_MUTED);
        let lresp = ui
            .add(
                egui::Label::new(RichText::new("Changes").size(12.0).strong().color(Palette::TEXT_BRIGHT))
                    .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if cresp.clicked() || lresp.clicked() {
            app.git_changes_open = !app.git_changes_open;
        }
    });

    if app.git_changes_open {
        let input_w = (panel_w - 8.0).max(80.0);
        let branch = app.git_status.branch.clone();
        let resp = ui.add(
            TextEdit::singleline(&mut app.commit_message)
                .hint_text(format!("Message (Ctrl+Enter on \"{branch}\")"))
                .desired_width(input_w),
        );
        let ctrl_enter =
            ui.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::Enter));
        let has_changes = app.git_status.total_changes() > 0;
        let can_commit = !app.commit_message.trim().is_empty() && has_changes;
        if ctrl_enter && (resp.has_focus() || can_commit) && can_commit {
            action = Some(GitAction::Commit);
        }

        ui.add_space(4.0);

        if can_commit || app.git_status.ahead == 0 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let main_w = (panel_w - 28.0).max(70.0);
                let label = if app.git_status.staged.is_empty() && has_changes {
                    format!("{}  Commit All", ph::CHECK)
                } else {
                    format!("{}  Commit", ph::CHECK)
                };
                if widgets::primary_btn(ui, &label, main_w, 26.0, can_commit) {
                    action = Some(GitAction::Commit);
                }
                ui.menu_button(ph::CARET_DOWN, |ui| {
                    if ui.add_enabled(can_commit, egui::Button::new("Commit")).clicked() {
                        action = Some(GitAction::Commit);
                        ui.close_menu();
                    }
                    if ui.add_enabled(can_commit, egui::Button::new("Commit & Push")).clicked() {
                        action = Some(GitAction::CommitPush);
                        ui.close_menu();
                    }
                    if ui.button("Sync Changes").clicked() {
                        action = Some(GitAction::Sync);
                        ui.close_menu();
                    }
                });
            });
        } else {
            let sync_label = format!(
                "{}  Sync Changes ({}↑ {}↓)",
                ph::ARROWS_CLOCKWISE,
                app.git_status.ahead,
                app.git_status.behind
            );
            if widgets::primary_btn(ui, &sync_label, panel_w - 2.0, 26.0, true) {
                action = Some(GitAction::Sync);
            }
        }

        ui.add_space(6.0);

        let staged = app.git_status.staged.clone();
        let unstaged = app.git_status.unstaged.clone();
        let untracked = app.git_status.untracked.clone();

        ScrollArea::vertical()
            .id_salt("git_changes_scroll")
            .max_height((changes_h - 86.0).max(70.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(panel_w);
                if !staged.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Staged Changes ({})", staged.len()))
                                .size(11.0)
                                .color(Palette::TEXT_MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::ghost_icon_btn(ui, ph::MINUS, "Unstage All", 20.0, 13.0) {
                                action = Some(GitAction::UnstageAll);
                            }
                        });
                    });
                    for entry in &staged {
                        draw_git_row(ui, panel_w, entry, false, &mut action);
                    }
                    ui.add_space(4.0);
                }

                let total_working = unstaged.len() + untracked.len();
                if total_working > 0 {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Changes ({total_working})"))
                                .size(11.0)
                                .color(Palette::TEXT_MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::ghost_icon_btn(ui, ph::PLUS, "Stage All", 20.0, 13.0) {
                                action = Some(GitAction::StageAll);
                            }
                        });
                    });
                    for entry in &unstaged {
                        draw_git_row(ui, panel_w, entry, false, &mut action);
                    }
                    for entry in &untracked {
                        draw_git_row(ui, panel_w, entry, true, &mut action);
                    }
                }

                if staged.is_empty() && total_working == 0 {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Working tree clean.").size(11.5).color(Palette::TEXT_MUTED));
                }
            });
    }

    ui.add_space(4.0);
    widgets::hairline(ui);
    ui.add_space(4.0);

    // --- Graph section ---
    ui.horizontal(|ui| {
        let (cr, cresp) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::click());
        let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
        icons::draw_chevron(ui.painter(), cr.center(), app.git_graph_open, Palette::TEXT_MUTED);
        let lresp = ui
            .add(
                egui::Label::new(RichText::new("Graph").size(12.0).strong().color(Palette::TEXT_BRIGHT))
                    .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if cresp.clicked() || lresp.clicked() {
            app.git_graph_open = !app.git_graph_open;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if widgets::ghost_icon_btn(ui, ph::ARROW_CLOCKWISE, "Refresh Graph", 20.0, 13.5) {
                app.request_git_refresh();
            }
            if widgets::ghost_icon_btn(ui, ph::ARROW_UP, "Push", 20.0, 13.5) {
                action = Some(GitAction::Push);
            }
            if widgets::ghost_icon_btn(ui, ph::ARROW_DOWN, "Pull", 20.0, 13.5) {
                action = Some(GitAction::Pull);
            }
            if widgets::ghost_icon_btn(ui, ph::ARROWS_LEFT_RIGHT, "Fetch", 20.0, 13.5) {
                action = Some(GitAction::Fetch);
            }
        });
    });

    if app.git_graph_open {
        let log_snapshot = app.git_log.clone();
        ScrollArea::vertical()
            .id_salt("git_graph_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(panel_w);
                let count = log_snapshot.len();
                for (idx, commit) in log_snapshot.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(panel_w, 22.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(3.0), Palette::BG_HOVER);
                    }

                    let gx = rect.left() + 10.0;
                    let gy = rect.center().y;
                    let line_color = Color32::from_rgb(0x37, 0x94, 0xFF);
                    if idx > 0 {
                        ui.painter().line_segment(
                            [egui::pos2(gx, rect.top()), egui::pos2(gx, gy)],
                            Stroke::new(1.6_f32, line_color),
                        );
                    }
                    if idx + 1 < count {
                        ui.painter().line_segment(
                            [egui::pos2(gx, gy), egui::pos2(gx, rect.bottom())],
                            Stroke::new(1.6_f32, line_color),
                        );
                    }
                    if idx == 0 {
                        ui.painter().circle_filled(egui::pos2(gx, gy), 3.8, Palette::BG_SIDEBAR);
                        ui.painter().circle_stroke(
                            egui::pos2(gx, gy),
                            3.8,
                            Stroke::new(1.7_f32, line_color),
                        );
                    } else {
                        ui.painter().circle_filled(egui::pos2(gx, gy), 3.1, line_color);
                    }

                    let mut right_edge = rect.right() - 4.0;
                    for ref_name in commit.refs.iter().take(2) {
                        let is_remote = ref_name.contains('/');
                        let pill_color = if is_remote {
                            Color32::from_rgb(0x6E, 0x4C, 0x9B)
                        } else {
                            Palette::ACCENT
                        };
                        let label = if is_remote {
                            ref_name.rsplit('/').next().unwrap_or(ref_name)
                        } else {
                            ref_name.as_str()
                        };
                        let pill_w = (label.len() as f32 * 6.0 + 12.0).min(74.0);
                        let pill_r = Rect::from_min_max(
                            egui::pos2(right_edge - pill_w, gy - 7.5),
                            egui::pos2(right_edge, gy + 7.5),
                        );
                        ui.painter().rect_filled(pill_r, Rounding::same(7.5), pill_color);
                        widgets::draw_clipped_text(
                            ui,
                            pill_r,
                            pill_r.center(),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(9.8),
                            Palette::TEXT_BRIGHT,
                        );
                        right_edge -= pill_w + 4.0;
                    }

                    let text_clip = Rect::from_min_max(
                        egui::pos2(gx + 12.0, rect.top()),
                        egui::pos2((right_edge - 4.0).max(gx + 20.0), rect.bottom()),
                    );
                    widgets::draw_clipped_text(
                        ui,
                        text_clip,
                        egui::pos2(gx + 12.0, gy),
                        Align2::LEFT_CENTER,
                        &commit.subject,
                        FontId::proportional(12.0),
                        if idx == 0 { Palette::TEXT_BRIGHT } else { Palette::TEXT },
                    );

                    let tooltip = format!(
                        "{}  ({})\n{} · {}",
                        commit.subject, commit.short_hash, commit.author, commit.date
                    );
                    if resp.on_hover_text(tooltip).clicked() {
                        action = Some(GitAction::OpenCommit {
                            hash: commit.hash.clone(),
                            short_hash: commit.short_hash.clone(),
                            subject: commit.subject.clone(),
                        });
                    }
                }
                if log_snapshot.is_empty() {
                    ui.label(RichText::new("No commits yet.").size(11.5).color(Palette::TEXT_MUTED));
                }
            });
    }

    if let Some(act) = action {
        match act {
            GitAction::OpenDiff { rel, staged, untracked } => app.open_diff(rel, staged, untracked),
            GitAction::OpenCommit { hash, short_hash, subject } => {
                app.open_commit_diff(hash, short_hash, subject)
            }
            GitAction::Stage(rel) => app.git_stage(&rel),
            GitAction::StageAll => app.git_stage_all(),
            GitAction::Unstage(rel) => app.git_unstage(&rel),
            GitAction::UnstageAll => app.git_unstage_all(),
            GitAction::Discard { rel, untracked } => app.git_discard(&rel, untracked),
            GitAction::Commit => app.git_commit(),
            GitAction::CommitPush => app.git_commit_and_push(),
            GitAction::Sync => app.git_sync(),
            GitAction::Pull => app.git_pull(),
            GitAction::Push => app.git_push(),
            GitAction::Fetch => app.git_fetch(),
        }
    }
}

enum GitAction {
    OpenDiff {
        rel: String,
        staged: bool,
        untracked: bool,
    },
    OpenCommit {
        hash: String,
        short_hash: String,
        subject: String,
    },
    Stage(String),
    StageAll,
    Unstage(String),
    UnstageAll,
    Discard {
        rel: String,
        untracked: bool,
    },
    Commit,
    CommitPush,
    Sync,
    Pull,
    Push,
    Fetch,
}

fn draw_git_row(
    ui: &mut Ui,
    row_w: f32,
    entry: &GitFileEntry,
    untracked: bool,
    action: &mut Option<GitAction>,
) {
    let filename = entry.rel_path.rsplit('/').next().unwrap_or(&entry.rel_path);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered()
        || ui
            .input(|i| i.pointer.hover_pos())
            .map(|p| rect.contains(p))
            .unwrap_or(false);

    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(3.0), Palette::BG_HOVER);
    }

    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        Vec2::splat(15.0),
    );
    icons::draw_file_icon(ui.painter(), icon_rect, filename);

    let color = widgets::git_color(entry.kind);
    ui.painter().text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        entry.kind.badge(),
        FontId::monospace(11.0),
        color,
    );

    let mut right_limit = rect.right() - 22.0;
    let mut clicked_sub = false;

    if hovered {
        let btn1 = Rect::from_center_size(egui::pos2(right_limit - 10.0, rect.center().y), Vec2::splat(18.0));
        let btn2 = Rect::from_center_size(egui::pos2(right_limit - 30.0, rect.center().y), Vec2::splat(18.0));
        let ptr = ui.input(|i| i.pointer.hover_pos());
        let over1 = ptr.map(|p| btn1.contains(p)).unwrap_or(false);
        let over2 = !entry.staged && ptr.map(|p| btn2.contains(p)).unwrap_or(false);

        if entry.staged {
            if over1 {
                ui.painter().rect_filled(btn1, Rounding::same(3.0), Palette::BG_INPUT);
            }
            ui.painter().text(
                btn1.center(),
                Align2::CENTER_CENTER,
                ph::MINUS,
                FontId::proportional(13.0),
                if over1 { Palette::TEXT_BRIGHT } else { Palette::TEXT_MUTED },
            );
            right_limit -= 24.0;
            if resp.clicked() && over1 {
                *action = Some(GitAction::Unstage(entry.rel_path.clone()));
                clicked_sub = true;
            }
        } else {
            if over1 {
                ui.painter().rect_filled(btn1, Rounding::same(3.0), Palette::BG_INPUT);
            }
            ui.painter().text(
                btn1.center(),
                Align2::CENTER_CENTER,
                ph::PLUS,
                FontId::proportional(13.0),
                if over1 { Palette::TEXT_BRIGHT } else { Palette::TEXT_MUTED },
            );
            if over2 {
                ui.painter().rect_filled(btn2, Rounding::same(3.0), Palette::BG_INPUT);
            }
            ui.painter().text(
                btn2.center(),
                Align2::CENTER_CENTER,
                ph::ARROW_U_UP_LEFT,
                FontId::proportional(12.5),
                if over2 { Palette::ERROR } else { Palette::TEXT_MUTED },
            );
            right_limit -= 44.0;
            if resp.clicked() {
                if over1 {
                    *action = Some(GitAction::Stage(entry.rel_path.clone()));
                    clicked_sub = true;
                } else if over2 {
                    *action = Some(GitAction::Discard {
                        rel: entry.rel_path.clone(),
                        untracked,
                    });
                    clicked_sub = true;
                }
            }
        }
    }

    let text_clip = Rect::from_min_max(
        egui::pos2(rect.left() + 26.0, rect.top()),
        egui::pos2(right_limit.max(rect.left() + 34.0), rect.bottom()),
    );
    widgets::draw_clipped_text(
        ui,
        text_clip,
        egui::pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        filename,
        FontId::proportional(12.4),
        color,
    );

    if resp.on_hover_text(&entry.rel_path).clicked() && !clicked_sub {
        *action = Some(GitAction::OpenDiff {
            rel: entry.rel_path.clone(),
            staged: entry.staged,
            untracked,
        });
    }
}
