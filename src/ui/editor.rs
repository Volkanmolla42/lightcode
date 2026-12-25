use egui::{Align, Button, Color32, FontId, Layout, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::app::LightCodeApp;
use crate::theme::Palette;
use crate::types::{DiffLineKind, TabContent};

pub fn draw_editor(app: &mut LightCodeApp, ui: &mut Ui) {
    if app.tabs.is_empty() {
        draw_welcome(app, ui);
        return;
    }

    draw_tab_bar(app, ui);
    draw_breadcrumb_and_find(app, ui);

    let active_idx = app.active_tab.min(app.tabs.len() - 1);
    let edit_mode = app.edit_mode;
    let find_query = if app.find_bar_open && !app.find_query.is_empty() {
        Some(app.find_query.clone())
    } else {
        None
    };

    let mut stage_action: Option<(String, bool)> = None;

    let tab = &mut app.tabs[active_idx];
    let rel_path = tab.rel_path.clone();
    let scroll_to_line = tab.scroll_to_line.take();

    match &mut tab.content {
        TabContent::BinaryOrError(msg) => {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(msg.as_str()).color(Palette::TEXT_MUTED).size(14.0));
            });
        }
        TabContent::Diff { staged, lines } => {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if *staged { "Staged Diff" } else { "Working Tree Diff" })
                        .size(11.5)
                        .color(Palette::TEXT_MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let btn_label = if *staged { "Unstage File" } else { "Stage File" };
                    if ui.small_button(btn_label).clicked() {
                        stage_action = Some((rel_path.clone(), *staged));
                    }
                });
            });
            ui.separator();

            let row_height = 19.0;
            let total_rows = lines.len();
            let font_id = FontId::monospace(13.0);

            ScrollArea::both()
                .id_salt(("diff_scroll", &rel_path, *staged))
                .auto_shrink([false, false])
                .show_rows(ui, row_height, total_rows, |ui, row_range| {
                    for idx in row_range {
                        let line = &lines[idx];
                        let (bg, fg) = match line.kind {
                            DiffLineKind::Add => (Palette::DIFF_ADD_BG, Palette::DIFF_ADD_TEXT),
                            DiffLineKind::Remove => (Palette::DIFF_DEL_BG, Palette::DIFF_DEL_TEXT),
                            DiffLineKind::Hunk => (Palette::DIFF_HUNK_BG, Palette::DIFF_HUNK_TEXT),
                            DiffLineKind::Header => (Palette::BG_SIDEBAR, Palette::TEXT_MUTED),
                            DiffLineKind::Context => (Color32::TRANSPARENT, Palette::TEXT),
                        };
                        let width = ui.available_width().max(600.0);
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
                        if bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(rect, 0.0, bg);
                        }
                        ui.painter().text(
                            egui::pos2(rect.left() + 10.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &line.text,
                            font_id.clone(),
                            fg,
                        );
                    }
                });
        }
        TabContent::File {
            text,
            original: _,
            highlight_line,
        } => {
            if edit_mode {
                ScrollArea::both()
                    .id_salt(("edit_scroll", &rel_path))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(text)
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .desired_rows(40)
                                .font(FontId::monospace(13.5))
                                .frame(false),
                        );
                    });
            } else {
                let lines: Vec<&str> = text.split('\n').collect();
                let total_rows = lines.len();
                let row_height = 19.5;
                let gutter_w = ((total_rows.max(1).to_string().len() as f32) * 9.0 + 18.0).max(42.0);
                let font_id = FontId::monospace(13.0);
                let syntax = app.syntax.find_syntax_for_path(&rel_path);

                let mut scroll_area = ScrollArea::both()
                    .id_salt(("code_scroll", &rel_path))
                    .auto_shrink([false, false]);
                if let Some(target_line) = scroll_to_line {
                    let y = (target_line.saturating_sub(6) as f32) * row_height;
                    scroll_area = scroll_area.vertical_scroll_offset(y);
                }

                scroll_area.show_rows(ui, row_height, total_rows, |ui, row_range| {
                    for idx in row_range {
                        let line_num = idx + 1;
                        let line_text = lines[idx];
                        let is_hl = *highlight_line == Some(line_num);
                        let row_w = ui.available_width().max(600.0);
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(row_w, row_height), Sense::hover());

                        if is_hl {
                            ui.painter().rect_filled(rect, 0.0, Palette::LINE_HIGHLIGHT);
                        }

                        ui.painter().text(
                            egui::pos2(rect.left() + gutter_w - 10.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            line_num.to_string(),
                            font_id.clone(),
                            if is_hl { Palette::TEXT_BRIGHT } else { Palette::LINE_NUM },
                        );

                        let job = app.syntax.highlight_line_to_job(
                            syntax,
                            line_text,
                            font_id.clone(),
                            find_query.as_deref(),
                        );
                        let galley = ui.painter().layout_job(job);
                        ui.painter().galley(
                            egui::pos2(rect.left() + gutter_w + 6.0, rect.top() + 2.0),
                            galley,
                            Palette::TEXT,
                        );
                    }
                });
            }
        }
    }

    if let Some((rel, was_staged)) = stage_action {
        if was_staged {
            app.git_unstage(&rel);
        } else {
            app.git_stage(&rel);
        }
        app.open_diff(rel, !was_staged, false);
    }
}

fn draw_tab_bar(app: &mut LightCodeApp, ui: &mut Ui) {
    let mut select_idx: Option<usize> = None;
    let mut close_idx: Option<usize> = None;

    egui::Frame::none()
        .fill(Palette::BG_TAB_BAR)
        .inner_margin(egui::Margin::symmetric(0.0, 0.0))
        .show(ui, |ui| {
            ScrollArea::horizontal()
                .id_salt("tab_bar_scroll")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 1.0;
                        for (idx, tab) in app.tabs.iter().enumerate() {
                            let active = idx == app.active_tab;
                            let bg = if active {
                                Palette::BG_TAB_ACTIVE
                            } else {
                                Palette::BG_TAB_INACTIVE
                            };
                            let label = if tab.is_diff() {
                                format!("{} [DIFF]", tab.title)
                            } else if tab.is_dirty() {
                                format!("● {}", tab.title)
                            } else {
                                tab.title.clone()
                            };

                            let frame = egui::Frame::none()
                                .fill(bg)
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0));
                            let inner = frame.show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let text_color = if active {
                                        Palette::TEXT_BRIGHT
                                    } else {
                                        Palette::TEXT_MUTED
                                    };
                                    if ui
                                        .add(
                                            Button::new(RichText::new(label).size(12.0).color(text_color))
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                        )
                                        .clicked()
                                    {
                                        select_idx = Some(idx);
                                    }
                                    if ui
                                        .add(
                                            Button::new(RichText::new("×").size(13.0).color(Palette::TEXT_MUTED))
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                        )
                                        .clicked()
                                    {
                                        close_idx = Some(idx);
                                    }
                                });
                            });

                            if active {
                                let r = inner.response.rect;
                                let top = egui::Rect::from_min_size(r.left_top(), Vec2::new(r.width(), 2.0));
                                ui.painter().rect_filled(top, 0.0, Palette::ACCENT);
                            }
                        }
                    });
                });
        });

    if let Some(i) = select_idx {
        app.active_tab = i;
    }
    if let Some(i) = close_idx {
        app.close_tab(i);
    }
}

fn draw_breadcrumb_and_find(app: &mut LightCodeApp, ui: &mut Ui) {
    let active_idx = app.active_tab.min(app.tabs.len() - 1);
    let rel = app.tabs[active_idx].rel_path.clone();
    let is_file = matches!(app.tabs[active_idx].content, TabContent::File { .. });
    let is_dirty = app.tabs[active_idx].is_dirty();

    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(RichText::new(rel).size(11.5).color(Palette::TEXT_MUTED));
        if is_file {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if ui.small_button("Find").clicked() {
                    app.find_bar_open = !app.find_bar_open;
                    app.focus_find_input = app.find_bar_open;
                }
                if is_dirty && ui.small_button("Save (Ctrl+S)").clicked() {
                    app.save_active_tab();
                }
                let toggle_label = if app.edit_mode { "View Mode" } else { "Edit" };
                if ui.small_button(toggle_label).clicked() {
                    app.edit_mode = !app.edit_mode;
                }
            });
        }
    });

    if app.find_bar_open && is_file {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("Find:").size(11.5).color(Palette::TEXT_MUTED));
            let resp = ui.add(
                TextEdit::singleline(&mut app.find_query)
                    .hint_text("Highlight text in file...")
                    .desired_width(220.0),
            );
            if app.focus_find_input {
                resp.request_focus();
                app.focus_find_input = false;
            }
            if ui.small_button("Next").clicked() {
                app.jump_to_next_in_file();
            }
            if ui.small_button("×").clicked() {
                app.find_bar_open = false;
                app.find_query.clear();
            }
        });
    }
    ui.separator();
}

fn draw_welcome(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(120.0);
        ui.label(RichText::new("lightcode").size(34.0).strong().color(Palette::TEXT_BRIGHT));
        ui.add_space(6.0);
        ui.label(
            RichText::new("Fast native Rust code review, search & Git")
                .size(13.5)
                .color(Palette::TEXT_MUTED),
        );
        ui.add_space(24.0);
        if app.root_path.is_none()
            && ui
                .add(
                    Button::new(RichText::new("Open Folder").size(13.5).color(Palette::TEXT_BRIGHT))
                        .fill(Palette::ACCENT)
                        .min_size(Vec2::new(150.0, 34.0)),
                )
                .clicked()
        {
            app.prompt_open_folder();
        } else {
            ui.label(RichText::new("Ctrl+P  →  Quick Open File").monospace().color(Palette::TEXT));
            ui.label(RichText::new("Ctrl+\"  →  Toggle Terminal").monospace().color(Palette::TEXT));
            ui.label(RichText::new("Ctrl+F  →  Find in File").monospace().color(Palette::TEXT));
        }
    });
}
