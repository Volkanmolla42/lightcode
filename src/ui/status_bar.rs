use egui::{Align, Align2, CursorIcon, FontId, Layout, Order, RichText, Rounding, Sense, Stroke, TextEdit, Ui, Vec2};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::services::tsserver::TsServerState;
use crate::theme::Palette;
use crate::ui::widgets;

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
    let mut checkout_branch: Option<String> = None;
    let mut create_branch: Option<String> = None;
    let mut branch_anchor_pos: Option<egui::Pos2> = None;

    ui.horizontal(|ui| {
        if app.git_status.is_repo {
            let text = format!(
                "{} {}  {} {}  {} {}",
                ph::GIT_BRANCH,
                app.git_status.branch,
                ph::ARROW_UP,
                app.git_status.ahead,
                ph::ARROW_DOWN,
                app.git_status.behind
            );
            let resp = ui
                .add(
                    egui::Label::new(RichText::new(text).size(11.5).color(Palette::TEXT))
                        .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Switch or Create Branch");
            branch_anchor_pos = Some(resp.rect.left_top());
            if resp.clicked() {
                app.branch_popup_open = !app.branch_popup_open;
                if app.branch_popup_open {
                    app.refresh_branch_list();
                    app.new_branch_name.clear();
                }
            }
        } else {
            ui.label(RichText::new("lightcode").size(11.5).color(Palette::TEXT_MUTED));
        }

        // Clickable TS Problems counter (Errors / Warnings)
        let (errs, warns) = app.ts_server.total_counts();
        let ts_status = app.ts_server.status();
        if errs > 0 || warns > 0 || ts_status == TsServerState::Running {
            ui.add_space(10.0);
            let diag_text = format!(
                "{} {}  {} {}",
                ph::X_CIRCLE,
                errs,
                ph::WARNING,
                warns
            );
            let diag_color = if errs > 0 {
                Palette::ERROR
            } else if warns > 0 {
                Palette::GIT_MODIFIED
            } else {
                Palette::TEXT_MUTED
            };
            if ui
                .add(
                    egui::Label::new(RichText::new(diag_text).size(11.5).color(diag_color))
                        .sense(egui::Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Toggle Problems (TypeScript Diagnostics)")
                .clicked()
            {
                app.open_problems_panel();
            }
        }

        if app.worker.pending_jobs > 0 {
            ui.add_space(6.0);
            ui.add(egui::Spinner::new().size(12.0).color(Palette::ACCENT_HOVER));
        }

        if let Some((toast, _)) = &app.toast {
            ui.add_space(8.0);
            let color = if toast.is_error {
                Palette::ERROR
            } else {
                Palette::ACCENT_HOVER
            };
            ui.label(RichText::new(&toast.text).size(11.5).color(color));
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let ts_label = match ts_status {
                TsServerState::Running => Some(("TS Server", Palette::ACCENT_HOVER)),
                TsServerState::NotInstalled => Some(("TS: not found", Palette::TEXT_MUTED)),
                TsServerState::Error(_) => Some(("TS: error", Palette::ERROR)),
                TsServerState::Idle => None,
            };
            if let Some((lbl, col)) = ts_label {
                ui.label(RichText::new(lbl).size(11.0).color(col));
                ui.add_space(10.0);
            }

            let wrap_label = if app.word_wrap { "Wrap: On" } else { "Wrap: Off" };
            if ui
                .add(
                    egui::Label::new(RichText::new(wrap_label).size(11.0).color(Palette::TEXT_MUTED))
                        .sense(egui::Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Toggle Word Wrap (Alt+Z)")
                .clicked()
            {
                app.toggle_word_wrap();
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new("Ctrl+P: Open  |  Ctrl+F: Find  |  Ctrl+\": Terminal")
                    .size(11.0)
                    .color(Palette::TEXT_MUTED),
            );
        });
    });

    if app.branch_popup_open && app.git_status.is_repo {
        let anchor = branch_anchor_pos.unwrap_or_else(|| {
            egui::pos2(12.0, ui.ctx().screen_rect().bottom() - 26.0)
        });
        let mut close_popup = false;
        let current_branch = app.git_status.branch.clone();
        let branches = app.branch_list.clone();

        egui::Area::new(egui::Id::new("status_branch_switcher"))
            .order(Order::Foreground)
            .fixed_pos(egui::pos2(anchor.x.max(8.0), anchor.y - 6.0))
            .pivot(Align2::LEFT_BOTTOM)
            .show(ui.ctx(), |ui| {
                egui::Frame::none()
                    .fill(Palette::BG_MODAL)
                    .stroke(Stroke::new(1.0_f32, Palette::BORDER_STRONG))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(250.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{}  Branches", ph::GIT_BRANCH))
                                    .size(12.0)
                                    .strong()
                                    .color(Palette::TEXT_BRIGHT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::ghost_icon_btn(ui, ph::X, "Close", 20.0, 12.0) {
                                    close_popup = true;
                                }
                            });
                        });
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                TextEdit::singleline(&mut app.new_branch_name)
                                    .hint_text("New branch name...")
                                    .desired_width(180.0),
                            );
                            let enter = (resp.has_focus() || resp.lost_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let can_create = !app.new_branch_name.trim().is_empty();
                            if widgets::primary_btn(ui, "Create", 56.0, 22.0, can_create)
                                || (enter && can_create)
                            {
                                create_branch = Some(app.new_branch_name.trim().to_string());
                            }
                        });

                        ui.add_space(6.0);
                        widgets::hairline(ui);
                        ui.add_space(4.0);

                        egui::ScrollArea::vertical()
                            .id_salt("branch_list_scroll")
                            .max_height(200.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for br in &branches {
                                    let is_cur = *br == current_branch;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(244.0, 24.0),
                                        Sense::click(),
                                    );
                                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                    if is_cur {
                                        ui.painter().rect_filled(
                                            rect,
                                            Rounding::same(3.0),
                                            Palette::BG_SELECTED,
                                        );
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            Rounding::same(3.0),
                                            Palette::BG_HOVER,
                                        );
                                    }
                                    let prefix = if is_cur {
                                        ph::CHECK
                                    } else {
                                        ph::GIT_BRANCH
                                    };
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 8.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        format!("{prefix}  {br}"),
                                        FontId::proportional(12.2),
                                        if is_cur {
                                            Palette::TEXT_BRIGHT
                                        } else {
                                            Palette::TEXT
                                        },
                                    );
                                    if resp.clicked() && !is_cur {
                                        checkout_branch = Some(br.clone());
                                    }
                                }
                            });

                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            close_popup = true;
                        }
                    });
            });

        if close_popup {
            app.branch_popup_open = false;
        }
    }

    if let Some(br) = checkout_branch {
        app.git_checkout_branch(&br);
    }
    if let Some(br) = create_branch {
        app.git_create_branch(&br);
    }
}
