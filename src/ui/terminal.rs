use egui::{
    text::LayoutJob, Align, Align2, Color32, CursorIcon, FontId, Key, Layout, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, TextEdit, TextFormat, Ui, Vec2,
};
use egui_phosphor::regular as ph;

use crate::app::{BottomTab, LightCodeApp};
use crate::theme::Palette;
use crate::ui::widgets;

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui, max_h: f32) {
    let full = ui.max_rect();

    // Top 5px drag-resize border
    let handle_rect =
        Rect::from_min_max(full.left_top(), egui::pos2(full.right(), full.top() + 5.0));
    let handle_resp = ui.interact(handle_rect, ui.id().with("term_resize"), Sense::drag());
    if handle_resp.hovered() || handle_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if handle_resp.dragged() {
        app.terminal_height =
            (app.terminal_height - handle_resp.drag_delta().y).clamp(120.0, max_h);
    }
    if handle_resp.drag_stopped() {
        app.save_persisted_state();
    }
    let active_drag = handle_resp.hovered() || handle_resp.dragged();
    ui.painter().line_segment(
        [full.left_top(), full.right_top()],
        Stroke::new(
            if active_drag { 2.0_f32 } else { 1.0_f32 },
            if active_drag { Palette::ACCENT } else { Palette::BORDER },
        ),
    );

    // Fixed 30px header
    let header_rect = Rect::from_min_max(
        egui::pos2(full.left() + 10.0, full.top() + 4.0),
        egui::pos2(full.right() - 10.0, full.top() + 34.0),
    );
    let mut spawn_new = false;
    let mut close_idx: Option<usize> = None;
    let mut select_idx: Option<usize> = None;
    let mut restart_active = false;
    let mut clear_active = false;
    let mut interrupt_active = false;

    let active_busy = app
        .terminals
        .get(app.active_terminal)
        .is_some_and(|t| t.session.is_busy());

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(header_rect), |ui| {
        ui.horizontal_centered(|ui| {
            let (errs, warns) = app.ts_server.total_counts();
            let prob_total = errs + warns;
            let prob_label = if prob_total > 0 {
                format!("Problems ({prob_total})")
            } else {
                "Problems".to_string()
            };
            let prob_w = (prob_label.len() as f32 * 6.5 + 18.0).max(68.0);
            let (prob_rect, prob_resp) =
                ui.allocate_exact_size(Vec2::new(prob_w, 22.0), Sense::click());
            let prob_resp = prob_resp.on_hover_cursor(CursorIcon::PointingHand);
            let prob_active = app.bottom_tab == BottomTab::Problems;
            if prob_active {
                ui.painter().rect_filled(
                    prob_rect,
                    Rounding::same(3.0),
                    Color32::from_rgb(0x2B, 0x2B, 0x2B),
                );
            } else if prob_resp.hovered() {
                ui.painter()
                    .rect_filled(prob_rect, Rounding::same(3.0), Palette::BG_HOVER);
            }
            ui.painter().text(
                prob_rect.center(),
                Align2::CENTER_CENTER,
                &prob_label,
                FontId::proportional(11.8),
                if prob_active {
                    Palette::TEXT_BRIGHT
                } else {
                    Palette::TEXT_MUTED
                },
            );
            if prob_resp.clicked() {
                app.bottom_tab = BottomTab::Problems;
            }

            let (_ref_sym, ref_list) = app.ts_server.references_list();
            let ref_label = if ref_list.is_empty() {
                "References".to_string()
            } else {
                format!("References ({})", ref_list.len())
            };
            let ref_w = (ref_label.len() as f32 * 6.4 + 18.0).max(76.0);
            let (ref_rect, ref_resp) =
                ui.allocate_exact_size(Vec2::new(ref_w, 22.0), Sense::click());
            let ref_resp = ref_resp.on_hover_cursor(CursorIcon::PointingHand);
            let ref_active = app.bottom_tab == BottomTab::References;
            if ref_active {
                ui.painter().rect_filled(
                    ref_rect,
                    Rounding::same(3.0),
                    Color32::from_rgb(0x2B, 0x2B, 0x2B),
                );
            } else if ref_resp.hovered() {
                ui.painter()
                    .rect_filled(ref_rect, Rounding::same(3.0), Palette::BG_HOVER);
            }
            ui.painter().text(
                ref_rect.center(),
                Align2::CENTER_CENTER,
                &ref_label,
                FontId::proportional(11.8),
                if ref_active {
                    Palette::TEXT_BRIGHT
                } else {
                    Palette::TEXT_MUTED
                },
            );
            if ref_resp.clicked() {
                app.bottom_tab = BottomTab::References;
            }

            let term_active = app.bottom_tab == BottomTab::Terminal;
            let any_busy = app.any_terminal_busy();
            let (tab_rect, tab_resp) = ui.allocate_exact_size(Vec2::new(66.0, 22.0), Sense::click());
            let tab_resp = tab_resp.on_hover_cursor(CursorIcon::PointingHand);
            if term_active {
                ui.painter().rect_filled(
                    tab_rect,
                    Rounding::same(3.0),
                    Color32::from_rgb(0x2B, 0x2B, 0x2B),
                );
            } else if tab_resp.hovered() {
                ui.painter()
                    .rect_filled(tab_rect, Rounding::same(3.0), Palette::BG_HOVER);
            }
            ui.painter().text(
                tab_rect.center(),
                Align2::CENTER_CENTER,
                if any_busy { "Terminal..." } else { "Terminal" },
                FontId::proportional(11.8),
                if term_active {
                    Palette::TEXT_BRIGHT
                } else {
                    Palette::TEXT_MUTED
                },
            );
            if tab_resp.clicked() {
                app.bottom_tab = BottomTab::Terminal;
                if app.terminals.is_empty() {
                    spawn_new = true;
                } else {
                    app.focus_terminal_input = true;
                }
            }

            // Multiple terminal session tabs when Terminal tab is active
            if term_active {
                ui.add_space(4.0);
                let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 14.0), Sense::hover());
                ui.painter().line_segment(
                    [sep_rect.center_top(), sep_rect.center_bottom()],
                    Stroke::new(1.0_f32, Palette::BORDER),
                );
                ui.add_space(4.0);

                for (idx, term) in app.terminals.iter().enumerate() {
                    let is_sel = idx == app.active_terminal;
                    let is_busy = term.session.is_busy();
                    let label = if is_busy {
                        format!("{} {}...", ph::TERMINAL_WINDOW, term.title)
                    } else {
                        format!("{} {}", ph::TERMINAL_WINDOW, term.title)
                    };
                    let pill_w = (label.len() as f32 * 6.0 + 30.0).clamp(78.0, 130.0);
                    let (pill_rect, pill_resp) =
                        ui.allocate_exact_size(Vec2::new(pill_w, 22.0), Sense::click());
                    let pill_resp = pill_resp.on_hover_cursor(CursorIcon::PointingHand);
                    let close_rect = Rect::from_center_size(
                        egui::pos2(pill_rect.right() - 10.0, pill_rect.center().y),
                        Vec2::new(14.0, 14.0),
                    );
                    let close_resp = ui
                        .interact(
                            close_rect,
                            ui.id().with(("term_tab_close", term.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);

                    if is_sel {
                        ui.painter().rect_filled(
                            pill_rect,
                            Rounding::same(3.0),
                            Color32::from_rgb(0x2B, 0x2B, 0x2B),
                        );
                        ui.painter().line_segment(
                            [
                                egui::pos2(pill_rect.left() + 2.0, pill_rect.bottom() - 1.0),
                                egui::pos2(pill_rect.right() - 2.0, pill_rect.bottom() - 1.0),
                            ],
                            Stroke::new(1.5_f32, Palette::ACCENT),
                        );
                    } else if pill_resp.hovered() || close_resp.hovered() {
                        ui.painter().rect_filled(
                            pill_rect,
                            Rounding::same(3.0),
                            Palette::BG_HOVER,
                        );
                    }

                    let text_clip = Rect::from_min_max(
                        egui::pos2(pill_rect.left() + 6.0, pill_rect.top()),
                        egui::pos2(pill_rect.right() - 18.0, pill_rect.bottom()),
                    );
                    widgets::draw_clipped_text(
                        ui,
                        text_clip,
                        egui::pos2(pill_rect.left() + 6.0, pill_rect.center().y),
                        Align2::LEFT_CENTER,
                        &label,
                        FontId::proportional(11.3),
                        if is_sel {
                            Palette::TEXT_BRIGHT
                        } else if is_busy {
                            Palette::ACCENT
                        } else {
                            Palette::TEXT_MUTED
                        },
                    );

                    if is_sel || pill_resp.hovered() || close_resp.hovered() {
                        if close_resp.hovered() {
                            ui.painter().rect_filled(
                                close_rect,
                                Rounding::same(2.0),
                                Palette::BG_HOVER,
                            );
                        }
                        ui.painter().text(
                            close_rect.center(),
                            Align2::CENTER_CENTER,
                            ph::X,
                            FontId::proportional(10.5),
                            if close_resp.hovered() {
                                Palette::TEXT_BRIGHT
                            } else {
                                Palette::TEXT_MUTED
                            },
                        );
                    }

                    if close_resp.clicked() || pill_resp.middle_clicked() {
                        close_idx = Some(idx);
                    } else if pill_resp.clicked() {
                        select_idx = Some(idx);
                    }
                }

                if widgets::ghost_icon_btn(ui, ph::PLUS, "New Terminal Tab", 22.0, 13.5) {
                    spawn_new = true;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if widgets::ghost_icon_btn(ui, ph::X, "Close Panel (Ctrl+\")", 22.0, 13.5) {
                    app.terminal_open = false;
                }
                if term_active {
                    if active_busy
                        && widgets::ghost_icon_btn(
                            ui,
                            ph::STOP_CIRCLE,
                            "Stop Running Process",
                            22.0,
                            14.5,
                        )
                    {
                        interrupt_active = true;
                    }
                    if widgets::ghost_icon_btn(
                        ui,
                        ph::TRASH,
                        "Clear Terminal (Ctrl+L)",
                        22.0,
                        14.0,
                    ) {
                        clear_active = true;
                    }
                    if widgets::ghost_icon_btn(
                        ui,
                        ph::ARROW_COUNTER_CLOCKWISE,
                        "Restart Active Shell",
                        22.0,
                        13.5,
                    ) {
                        restart_active = true;
                    }
                }
            });
        });
    });

    if let Some(idx) = select_idx {
        app.active_terminal = idx;
        app.focus_terminal_input = true;
    }
    if let Some(idx) = close_idx {
        app.close_terminal(idx);
        if !app.terminal_open {
            return;
        }
    }
    if spawn_new {
        app.spawn_terminal();
    }
    if interrupt_active {
        let ctx = app.egui_ctx.clone();
        if let Some(term) = app.active_terminal_mut() {
            term.session.interrupt(ctx);
        }
        app.focus_terminal_input = true;
    }
    if clear_active {
        if let Some(term) = app.active_terminal_mut() {
            term.session.clear();
        }
    }
    if restart_active {
        let cwd = app
            .root_path
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let ctx = app.egui_ctx.clone();
        if let Some(term) = app.active_terminal_mut() {
            term.session.start(&cwd, ctx);
        }
        app.focus_terminal_input = true;
    }

    let div_y = full.top() + 35.0;
    ui.painter().line_segment(
        [egui::pos2(full.left(), div_y), egui::pos2(full.right(), div_y)],
        Stroke::new(1.0_f32, Palette::BORDER),
    );

    let body_rect = Rect::from_min_max(
        egui::pos2(full.left() + 10.0, div_y + 4.0),
        egui::pos2(full.right() - 8.0, full.bottom() - 6.0),
    );
    if body_rect.height() < 20.0 || body_rect.width() < 40.0 {
        return;
    }

    if app.bottom_tab == BottomTab::Problems {
        draw_problems_body(app, ui, body_rect);
        return;
    }
    if app.bottom_tab == BottomTab::References {
        draw_references_body(app, ui, body_rect);
        return;
    }

    if app.terminals.is_empty() {
        app.spawn_terminal();
    }

    let body_resp = ui.interact(body_rect, ui.id().with("term_body_click"), Sense::click());
    if body_resp.clicked() {
        app.focus_terminal_input = true;
    }

    let active_idx = app.active_terminal.min(app.terminals.len().saturating_sub(1));
    app.active_terminal = active_idx;
    let term_id = app.terminals[active_idx].id;
    let lines_snapshot = app.terminals[active_idx]
        .session
        .output_lines
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default();
    let cwd = app.terminals[active_idx].session.cwd_display();
    let prompt = format!("PS {cwd}> ");
    let font = FontId::monospace(12.8);

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(body_rect);
        let term = &mut app.terminals[active_idx].session;
        let mut scroll = ScrollArea::vertical()
            .id_salt(("vscode_terminal_scroll", term_id))
            .auto_shrink([false, false]);
        if term.scroll_to_bottom {
            scroll = scroll.stick_to_bottom(true);
            term.scroll_to_bottom = false;
        }

        scroll.show(ui, |ui| {
            ui.set_min_width(body_rect.width() - 8.0);
            ui.spacing_mut().item_spacing.y = 1.5;

            for line in &lines_snapshot {
                let mut job = LayoutJob::default();
                for span in &line.spans {
                    job.append(
                        &span.text,
                        0.0,
                        TextFormat {
                            font_id: font.clone(),
                            color: span.color,
                            ..Default::default()
                        },
                    );
                }
                ui.add(egui::Label::new(job).selectable(true).wrap());
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 16.0), Sense::hover());
                ui.painter().circle_stroke(
                    dot_rect.center(),
                    2.5,
                    Stroke::new(1.1_f32, Palette::TEXT_MUTED),
                );
                ui.label(RichText::new(&prompt).font(font.clone()).color(Palette::TEXT));

                let rem_w = (body_rect.width() - (prompt.len() as f32 * 7.8) - 26.0).max(100.0);
                let resp = ui.add(
                    TextEdit::singleline(&mut term.input)
                        .frame(false)
                        .desired_width(rem_w)
                        .font(font.clone())
                        .text_color(Palette::TEXT_BRIGHT),
                );
                if app.focus_terminal_input {
                    resp.request_focus();
                    app.focus_terminal_input = false;
                }
                if resp.has_focus() {
                    if ui.input(|i| {
                        (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(Key::L)
                    }) {
                        term.clear();
                    }
                    if ui.input(|i| i.key_pressed(Key::ArrowUp)) && !term.history.is_empty() {
                        let next_idx = match term.history_index {
                            None => term.history.len() - 1,
                            Some(0) => 0,
                            Some(i) => i - 1,
                        };
                        term.history_index = Some(next_idx);
                        term.input = term.history[next_idx].clone();
                    }
                    if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                        if let Some(i) = term.history_index {
                            if i + 1 < term.history.len() {
                                term.history_index = Some(i + 1);
                                term.input = term.history[i + 1].clone();
                            } else {
                                term.history_index = None;
                                term.input.clear();
                            }
                        }
                    }
                }
                if (resp.lost_focus() || resp.has_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    let cmd = std::mem::take(&mut term.input);
                    term.send_command(&cmd);
                    resp.request_focus();
                }
            });
        });
    });
}

fn draw_problems_body(app: &mut LightCodeApp, ui: &mut Ui, body_rect: Rect) {
    let mut jump: Option<(std::path::PathBuf, String, usize)> = None;
    let active_tab = app.tabs.get(app.active_tab).cloned();
    let diags = active_tab
        .as_ref()
        .map(|t| app.ts_server.diagnostics_for(&t.path))
        .unwrap_or_default();

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(body_rect);
        if diags.is_empty() {
            ui.label(
                RichText::new("No TypeScript problems detected in the active file.")
                    .size(12.0)
                    .color(Palette::TEXT_MUTED),
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt("problems_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = body_rect.width() - 8.0;
                for d in &diags {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(3.0), Palette::BG_HOVER);
                    }
                    let (icon, color) = if d.is_warning {
                        (ph::WARNING, Palette::GIT_MODIFIED)
                    } else {
                        (ph::X_CIRCLE, Palette::ERROR)
                    };
                    ui.painter().text(
                        egui::pos2(rect.left() + 8.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        icon,
                        FontId::proportional(13.0),
                        color,
                    );
                    let loc = format!("Ln {}, Col {}  TS{}", d.line, d.col, d.code);
                    let loc_w = 130.0_f32;
                    let msg_clip = Rect::from_min_max(
                        egui::pos2(rect.left() + 26.0, rect.top()),
                        egui::pos2((rect.right() - loc_w).max(rect.left() + 40.0), rect.bottom()),
                    );
                    widgets::draw_clipped_text(
                        ui,
                        msg_clip,
                        egui::pos2(rect.left() + 26.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &d.message,
                        FontId::proportional(12.0),
                        Palette::TEXT,
                    );
                    ui.painter().text(
                        egui::pos2(rect.right() - 8.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        loc,
                        FontId::monospace(11.0),
                        Palette::TEXT_MUTED,
                    );
                    if resp.on_hover_text(&d.message).clicked() {
                        if let Some(tab) = &active_tab {
                            jump = Some((tab.path.clone(), tab.rel_path.clone(), d.line));
                        }
                    }
                }
            });
    });

    if let Some((path, rel, line)) = jump {
        app.open_file(path, rel, Some(line));
    }
}

fn draw_references_body(app: &mut LightCodeApp, ui: &mut Ui, body_rect: Rect) {
    let mut jump: Option<(std::path::PathBuf, String, usize)> = None;
    let (sym, refs) = app.ts_server.references_list();
    let root = app.root_path.clone();

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(body_rect);
        if refs.is_empty() {
            ui.label(
                RichText::new("Press Shift+F12 on a TypeScript symbol to find all references.")
                    .size(12.0)
                    .color(Palette::TEXT_MUTED),
            );
            return;
        }
        if !sym.is_empty() {
            ui.label(
                RichText::new(format!("{}  {} references for '{sym}'", ph::MAGNIFYING_GLASS, refs.len()))
                    .size(11.5)
                    .color(Palette::ACCENT_HOVER),
            );
            ui.add_space(2.0);
        }
        ScrollArea::vertical()
            .id_salt("references_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = body_rect.width() - 8.0;
                for r in &refs {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(3.0), Palette::BG_HOVER);
                    }
                    let rel = root
                        .as_deref()
                        .map(|rt| crate::services::fs::to_rel_slash(rt, &r.file))
                        .unwrap_or_else(|| r.file.to_string_lossy().to_string());
                    let loc = format!("{rel}:{}", r.line);
                    let loc_w = 210.0_f32.min(row_w * 0.42);
                    let loc_clip = Rect::from_min_max(
                        egui::pos2(rect.left() + 8.0, rect.top()),
                        egui::pos2(rect.left() + loc_w, rect.bottom()),
                    );
                    widgets::draw_clipped_text(
                        ui,
                        loc_clip,
                        egui::pos2(rect.left() + 8.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &loc,
                        FontId::monospace(11.2),
                        Palette::ACCENT_HOVER,
                    );
                    let code_clip = Rect::from_min_max(
                        egui::pos2(rect.left() + loc_w + 10.0, rect.top()),
                        egui::pos2(rect.right() - 8.0, rect.bottom()),
                    );
                    widgets::draw_clipped_text(
                        ui,
                        code_clip,
                        egui::pos2(rect.left() + loc_w + 10.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &r.line_text,
                        FontId::monospace(11.5),
                        Palette::TEXT,
                    );
                    if resp.on_hover_text(format!("{loc}\n{}", r.line_text)).clicked() {
                        jump = Some((r.file.clone(), rel, r.line));
                    }
                }
            });
    });

    if let Some((path, rel, line)) = jump {
        app.open_file(path, rel, Some(line));
    }
}
