use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Layout, Order, Rect, RichText, Rounding,
    ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::model::{DiffLine, DiffLineKind, TabContent};
use crate::services::git as git_svc;
use crate::services::tsserver::TsServerClient;
use crate::theme::Palette;
use crate::ui::{icons, widgets};

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
    if app.tabs.is_empty() {
        draw_welcome(app, ui);
        return;
    }

    draw_tab_bar(app, ui);
    if app.tabs.is_empty() {
        draw_welcome(app, ui);
        return;
    }

    let active_idx = app.active_tab.min(app.tabs.len().saturating_sub(1));
    let mut stage_action: Option<(String, bool)> = None;
    let mut toggle_diff_split = false;
    let mut ts_sync: Option<(PathBuf, String)> = None;
    let mut ts_go_to_def: Option<(PathBuf, usize, usize)> = None;
    let mut ts_hovered_pos: Option<(PathBuf, usize, usize, egui::Pos2)> = None;

    let syntax = &app.syntax;
    let word_wrap = app.word_wrap;
    let diff_split = app.diff_split;
    let active_path = app.tabs[active_idx].path.clone();
    let is_ts_file = TsServerClient::is_ts_js_file(&active_path);
    let active_diags = app.ts_server.diagnostics_for(&active_path);

    let tab = &mut app.tabs[active_idx];
    let rel_path = tab.rel_path.clone();
    let scroll_to_line = tab.scroll_to_line.take();

    match &mut tab.content {
        TabContent::Error(msg) => {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(msg.as_str())
                        .color(Palette::TEXT_MUTED)
                        .size(13.5),
                );
            });
        }
        TabContent::Diff {
            staged,
            lines,
            split_rows,
        } => {
            let is_commit_diff = rel_path.starts_with("commit:");
            egui::Frame::none()
                .fill(Palette::BG_SIDEBAR)
                .inner_margin(egui::Margin::symmetric(12.0, 4.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let status_text = if is_commit_diff {
                            "Commit diff"
                        } else if *staged {
                            "Staged changes"
                        } else {
                            "Working tree changes"
                        };
                        ui.label(
                            RichText::new(status_text)
                                .size(11.5)
                                .color(Palette::TEXT_MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if !is_commit_diff {
                                let label = if *staged {
                                    "Unstage file"
                                } else {
                                    "Stage file"
                                };
                                if widgets::primary_btn(ui, label, 88.0, 22.0, true) {
                                    stage_action = Some((rel_path.clone(), *staged));
                                }
                            }
                            let mode_label = if diff_split {
                                format!("{} Split", ph::COLUMNS)
                            } else {
                                format!("{} Unified", ph::ROWS)
                            };
                            let (btn_rect, btn_resp) =
                                ui.allocate_exact_size(Vec2::new(76.0, 22.0), Sense::click());
                            let btn_resp = btn_resp.on_hover_cursor(CursorIcon::PointingHand);
                            ui.painter().rect_filled(
                                btn_rect,
                                Rounding::same(3.0),
                                if btn_resp.hovered() {
                                    Palette::BG_HOVER
                                } else {
                                    Palette::BG_INPUT
                                },
                            );
                            ui.painter().rect_stroke(
                                btn_rect,
                                Rounding::same(3.0),
                                Stroke::new(1.0_f32, Palette::BORDER),
                            );
                            ui.painter().text(
                                btn_rect.center(),
                                Align2::CENTER_CENTER,
                                mode_label,
                                FontId::proportional(11.3),
                                Palette::TEXT,
                            );
                            if btn_resp
                                .on_hover_text("Toggle Side-by-Side / Unified Diff")
                                .clicked()
                            {
                                toggle_diff_split = true;
                            }
                        });
                    });
                });
            widgets::hairline(ui);

            if diff_split {
                draw_split_diff(ui, syntax, &rel_path, *staged, split_rows, scroll_to_line);
            } else {
                draw_unified_diff(ui, &rel_path, *staged, lines);
            }
        }
        TabContent::File {
            text,
            original: _,
            highlight_line,
        } => {
            let font_id = FontId::monospace(14.0);
            let line_count = text.bytes().filter(|&b| b == b'\n').count() + 1;
            let row_height = 19.5_f32;
            let gutter_w = ((line_count.max(1).to_string().len() as f32) * 9.0 + 30.0).max(52.0);
            let rel_for_layouter = rel_path.clone();
            let viewport_w = ui.available_width();
            let editor_w = (viewport_w - gutter_w - 28.0).max(200.0);

            let mut scroll_area = if word_wrap {
                ScrollArea::vertical()
            } else {
                ScrollArea::both()
            }
            .id_salt(("code_edit_scroll", &rel_path))
            .auto_shrink([false, false]);
            if let Some(target_line) = scroll_to_line {
                let y = (target_line.saturating_sub(6) as f32) * row_height;
                scroll_area = scroll_area.vertical_scroll_offset(y);
            }

            scroll_area.show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    let gutter_left = ui.cursor().left();
                    let gutter_top = ui.cursor().top();
                    ui.add_space(gutter_w + 16.0);

                    let mut layouter = |ui: &Ui, string: &str, wrap_width: f32| {
                        let effective_wrap = if word_wrap {
                            wrap_width.min(editor_w).max(160.0)
                        } else {
                            f32::INFINITY
                        };
                        let job = syntax.highlight_text(
                            &rel_for_layouter,
                            string,
                            font_id.clone(),
                            effective_wrap,
                        );
                        ui.fonts(|f| f.layout_job(job))
                    };

                    let output = TextEdit::multiline(text)
                        .id_source(("editor_input", &rel_path))
                        .code_editor()
                        .lock_focus(true)
                        .frame(false)
                        .desired_width(if word_wrap { editor_w } else { f32::INFINITY })
                        .desired_rows(line_count.max(32))
                        .margin(egui::Margin::symmetric(0.0, 4.0))
                        .font(font_id.clone())
                        .layouter(&mut layouter)
                        .show(ui);

                    if output.response.changed() && is_ts_file {
                        ts_sync = Some((active_path.clone(), text.clone()));
                    }

                    // Active cursor line (1-based) for VS Code active line highlight
                    let cursor_line = output
                        .cursor_range
                        .map(|cr| char_index_to_line_col(text, cr.primary.ccursor.index).0);

                    // TS Server Hover (quickinfo) & Ctrl+Click Go to Definition
                    if is_ts_file {
                        let hover_pos = ui.input(|i| i.pointer.hover_pos());
                        let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                        let clicked = ui.input(|i| i.pointer.primary_clicked());
                        if let Some(pos) = hover_pos {
                            if output.response.rect.contains(pos) {
                                let local = pos - output.galley_pos;
                                let cursor = output.galley.cursor_from_pos(local);
                                let char_idx = cursor.ccursor.index;
                                if is_ident_at_char(text, char_idx) {
                                    let (ln, col) = char_index_to_line_col(text, char_idx);
                                    if ctrl_held {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        if clicked {
                                            ts_go_to_def = Some((active_path.clone(), ln, col));
                                        }
                                    } else {
                                        ts_hovered_pos = Some((active_path.clone(), ln, col, pos));
                                    }
                                }
                            }
                        }
                    }

                    let text_h = output.response.rect.height().max(ui.available_height());
                    let gutter_rect = Rect::from_min_size(
                        egui::pos2(gutter_left, gutter_top),
                        Vec2::new(gutter_w, text_h),
                    );
                    ui.painter().rect_filled(gutter_rect, 0.0, Palette::BG_EDITOR);

                    let clip = ui.clip_rect();
                    let galley_pos = output.galley_pos;
                    let space_w = ui.fonts(|f| f.glyph_width(&font_id, ' '));
                    let indent_step = detect_indent_step(&rel_path, text);
                    let mut logical_lines = text.split('\n');
                    let guide_color = Color32::from_rgb(0x40, 0x40, 0x40);
                    let active_line_border = Color32::from_rgb(0x28, 0x28, 0x28);

                    let mut logical_line = 1usize;
                    let mut is_new_logical_line = true;

                    for row in &output.galley.rows {
                        if is_new_logical_line {
                            let src_line = logical_lines.next();
                            let y_top = galley_pos.y + row.rect.top();
                            let y_bot = galley_pos.y + row.rect.bottom();
                            let y_mid = galley_pos.y + row.rect.center().y;
                            if y_top <= clip.bottom() + row_height
                                && y_bot >= clip.top() - row_height
                            {
                                let line_diag = active_diags.iter().find(|d| d.line == logical_line);
                                let is_active = cursor_line == Some(logical_line)
                                    || *highlight_line == Some(logical_line);

                                // VS Code active line subtle top/bottom frame across editor
                                if is_active {
                                    let row_right = output.response.rect.right().max(clip.right());
                                    let top_seg = [
                                        egui::pos2(galley_pos.x - 4.0, y_top),
                                        egui::pos2(row_right, y_top),
                                    ];
                                    let bot_seg = [
                                        egui::pos2(galley_pos.x - 4.0, y_bot),
                                        egui::pos2(row_right, y_bot),
                                    ];
                                    ui.painter().line_segment(
                                        top_seg,
                                        Stroke::new(1.0_f32, active_line_border),
                                    );
                                    ui.painter().line_segment(
                                        bot_seg,
                                        Stroke::new(1.0_f32, active_line_border),
                                    );
                                }

                                // VS Code vertical indent guides
                                if let Some(src_line) = src_line {
                                    let spaces = leading_indent_columns(src_line, indent_step);
                                    let levels = spaces / indent_step;
                                    for lvl in 0..levels {
                                        let gx = galley_pos.x
                                            + (lvl * indent_step) as f32 * space_w
                                            + 0.5;
                                        ui.painter().line_segment(
                                            [egui::pos2(gx, y_top), egui::pos2(gx, y_bot)],
                                            Stroke::new(1.0_f32, guide_color),
                                        );
                                    }
                                }

                                if let Some(d) = line_diag {
                                    let dot_color = if d.is_warning {
                                        Palette::GIT_MODIFIED
                                    } else {
                                        Palette::ERROR
                                    };
                                    ui.painter().circle_filled(
                                        egui::pos2(gutter_rect.left() + 8.0, y_mid),
                                        3.2,
                                        dot_color,
                                    );
                                }
                                ui.painter().text(
                                    egui::pos2(gutter_rect.right() - 10.0, y_mid),
                                    Align2::RIGHT_CENTER,
                                    logical_line.to_string(),
                                    font_id.clone(),
                                    if line_diag.is_some() {
                                        Palette::ERROR
                                    } else if is_active {
                                        Color32::from_rgb(0xCC, 0xCC, 0xCC)
                                    } else {
                                        Palette::LINE_NUM
                                    },
                                );
                            }
                            logical_line += 1;
                        }
                        is_new_logical_line = row.ends_with_newline;
                    }
                });
            });
        }
    }

    if toggle_diff_split {
        app.diff_split = !app.diff_split;
        app.save_persisted_state();
    }

    if let Some((path, content)) = ts_sync {
        if let Some(root) = app.root_path.clone() {
            app.ts_server.ensure_started(&root, app.egui_ctx.clone());
            app.ts_server.open_or_update(&path, &content);
        }
    }

    if let Some((path, line, col)) = ts_go_to_def {
        if let Some(root) = app.root_path.clone() {
            app.ts_server.ensure_started(&root, app.egui_ctx.clone());
            app.ts_server.request_definition(&path, line, col);
        }
    }

    if let Some((path, line, col, pointer_pos)) = ts_hovered_pos {
        let same_target = app
            .ts_hover_target
            .as_ref()
            .is_some_and(|(p, l, c)| *p == path && *l == line && c.abs_diff(col) <= 1);
        if !same_target {
            app.ts_hover_target = Some((path.clone(), line, col));
            app.ts_hover_since = Some(Instant::now());
            app.ts_hover_requested = false;
        } else if !app.ts_hover_requested
            && app
                .ts_hover_since
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(220))
        {
            if let Some(root) = app.root_path.clone() {
                app.ts_server.ensure_started(&root, app.egui_ctx.clone());
                app.ts_server.request_quickinfo(&path, line, col);
            }
            app.ts_hover_requested = true;
        }

        if let Some(info) = app.ts_server.hover_for(&path, line, col) {
            draw_ts_hover_popup(ui.ctx(), pointer_pos, &info.display_string, &info.documentation);
        }
    } else if app.ts_hover_target.is_some() {
        app.ts_hover_target = None;
        app.ts_hover_since = None;
        app.ts_hover_requested = false;
        app.ts_server.clear_hover();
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

fn draw_ts_hover_popup(
    ctx: &egui::Context,
    pointer_pos: egui::Pos2,
    display_string: &str,
    documentation: &str,
) {
    let screen = ctx.screen_rect();
    let x = (pointer_pos.x + 8.0).clamp(screen.left() + 8.0, (screen.right() - 420.0).max(8.0));
    let y = if pointer_pos.y > screen.top() + 140.0 {
        pointer_pos.y - 12.0
    } else {
        pointer_pos.y + 18.0
    };
    let anchor_above = pointer_pos.y > screen.top() + 140.0;

    egui::Area::new(egui::Id::new("ts_hover_popup"))
        .order(Order::Tooltip)
        .interactable(false)
        .fixed_pos(egui::pos2(x, y))
        .pivot(if anchor_above {
            Align2::LEFT_BOTTOM
        } else {
            Align2::LEFT_TOP
        })
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(Color32::from_rgb(0x25, 0x25, 0x26))
                .stroke(Stroke::new(1.0_f32, Palette::BORDER_STRONG))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                .show(ui, |ui| {
                    ui.set_max_width(480.0);
                    if !display_string.is_empty() {
                        ui.label(
                            RichText::new(display_string)
                                .font(FontId::monospace(12.0))
                                .color(Color32::from_rgb(0x9C, 0xDC, 0xFE)),
                        );
                    }
                    if !documentation.is_empty() {
                        ui.add_space(4.0);
                        widgets::hairline(ui);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(documentation)
                                .size(11.8)
                                .color(Palette::TEXT),
                        );
                    }
                });
        });
}

fn draw_unified_diff(ui: &mut Ui, rel_path: &str, staged: bool, lines: &[DiffLine]) {
    let row_height = 20.0;
    let total_rows = lines.len();
    let font_id = FontId::monospace(13.0);

    ScrollArea::both()
        .id_salt(("diff_scroll_unified", rel_path, staged))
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
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
                if bg != Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, 0.0, bg);
                }
                ui.painter().text(
                    egui::pos2(rect.left() + 12.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &line.text,
                    font_id.clone(),
                    fg,
                );
            }
        });
}

fn draw_split_diff(
    ui: &mut Ui,
    syntax: &crate::services::syntax::SyntaxHighlighter,
    rel_path: &str,
    staged: bool,
    rows: &[git_svc::SplitDiffRow],
    scroll_to_line: Option<usize>,
) {
    let row_height = 19.5_f32;
    let total_rows = rows.len();
    let font_id = FontId::monospace(13.5);
    let num_font = FontId::monospace(12.0);
    let space_w = ui.fonts(|f| f.glyph_width(&font_id, ' '));
    let jobs = syntax.highlight_split_diff(rel_path, rows, &font_id);

    // VS Code Dark Modern diff colors
    let del_bg = Color32::from_rgb(0x3D, 0x1E, 0x1E);
    let del_inline_bg = Color32::from_rgb(0x6E, 0x24, 0x24);
    let add_bg = Color32::from_rgb(0x24, 0x35, 0x22);
    let add_inline_bg = Color32::from_rgb(0x3E, 0x5B, 0x2A);
    let hatch_bg = Color32::from_rgb(0x1B, 0x1B, 0x1B);
    let hatch_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x2E, 0x2E, 0x2E));

    let area_rect = ui.available_rect_before_wrap();
    let ruler_w = 10.0_f32;

    let mut scroll = ScrollArea::vertical()
        .id_salt(("diff_scroll_split", rel_path, staged))
        .auto_shrink([false, false]);
    if let Some(target_row) = scroll_to_line {
        let y = (target_row.saturating_sub(6) as f32) * row_height;
        scroll = scroll.vertical_scroll_offset(y);
    }

    scroll.show_rows(ui, row_height, total_rows, |ui, row_range| {
        let full_w = (ui.available_width() - ruler_w).max(480.0);
        let half_w = (full_w * 0.5).floor();
        let gutter_w = 50.0_f32;

        for idx in row_range {
            let row = &rows[idx];
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(full_w, row_height), Sense::hover());

            if row.is_banner {
                let (bg, fg) = if row.banner_kind == DiffLineKind::Hunk {
                    (Palette::DIFF_HUNK_BG, Palette::DIFF_HUNK_TEXT)
                } else {
                    (Palette::BG_SIDEBAR, Palette::TEXT_BRIGHT)
                };
                ui.painter().rect_filled(rect, 0.0, bg);
                widgets::draw_clipped_text(
                    ui,
                    rect.shrink2(Vec2::new(10.0, 0.0)),
                    egui::pos2(rect.left() + 10.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &row.banner_text,
                    font_id.clone(),
                    fg,
                );
                continue;
            }

            let left_rect = Rect::from_min_size(rect.left_top(), Vec2::new(half_w, row_height));
            let right_rect = Rect::from_min_max(
                egui::pos2(rect.left() + half_w, rect.top()),
                rect.right_bottom(),
            );

            // --- LEFT PANE (OLD) ---
            let l_code_x = left_rect.left() + gutter_w + 8.0;
            let l_code_rect = Rect::from_min_max(
                egui::pos2(l_code_x, left_rect.top()),
                egui::pos2(left_rect.right() - 4.0, left_rect.bottom()),
            );
            if row.left_num.is_none() {
                draw_diagonal_hatch(ui, left_rect, hatch_bg, hatch_stroke);
            } else {
                if row.left_kind == DiffLineKind::Remove {
                    ui.painter().rect_filled(left_rect, 0.0, del_bg);
                    if let Some((s, e)) = row.left_hl {
                        let hx0 = l_code_x + (s as f32) * space_w;
                        let hx1 = (l_code_x + (e as f32) * space_w).min(l_code_rect.right());
                        if hx1 > hx0 {
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    egui::pos2(hx0, left_rect.top()),
                                    egui::pos2(hx1, left_rect.bottom()),
                                ),
                                0.0,
                                del_inline_bg,
                            );
                        }
                    }
                    ui.painter().text(
                        egui::pos2(left_rect.left() + gutter_w - 2.0, left_rect.center().y),
                        Align2::CENTER_CENTER,
                        "-",
                        num_font.clone(),
                        Color32::from_rgb(0xF1, 0x4C, 0x4C),
                    );
                }
                if let Some(n) = row.left_num {
                    ui.painter().text(
                        egui::pos2(left_rect.left() + gutter_w - 12.0, left_rect.center().y),
                        Align2::RIGHT_CENTER,
                        n.to_string(),
                        num_font.clone(),
                        if row.left_kind == DiffLineKind::Remove {
                            Color32::from_rgb(0xCC, 0xCC, 0xCC)
                        } else {
                            Palette::LINE_NUM
                        },
                    );
                }
                if let Some(job) = jobs.0.get(idx).and_then(|j| j.as_ref()) {
                    let painter = ui
                        .painter()
                        .with_clip_rect(l_code_rect.intersect(ui.clip_rect()));
                    let galley = painter.layout_job(job.clone());
                    painter.galley(
                        egui::pos2(l_code_x, left_rect.top()),
                        galley,
                        Palette::TEXT,
                    );
                }
            }

            // --- RIGHT PANE (NEW) ---
            let r_code_x = right_rect.left() + gutter_w + 8.0;
            let r_code_rect = Rect::from_min_max(
                egui::pos2(r_code_x, right_rect.top()),
                egui::pos2(right_rect.right() - 4.0, right_rect.bottom()),
            );
            if row.right_num.is_none() {
                draw_diagonal_hatch(ui, right_rect, hatch_bg, hatch_stroke);
            } else {
                if row.right_kind == DiffLineKind::Add {
                    ui.painter().rect_filled(right_rect, 0.0, add_bg);
                    if let Some((s, e)) = row.right_hl {
                        let hx0 = r_code_x + (s as f32) * space_w;
                        let hx1 = (r_code_x + (e as f32) * space_w).min(r_code_rect.right());
                        if hx1 > hx0 {
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    egui::pos2(hx0, right_rect.top()),
                                    egui::pos2(hx1, right_rect.bottom()),
                                ),
                                0.0,
                                add_inline_bg,
                            );
                        }
                    }
                    ui.painter().text(
                        egui::pos2(right_rect.left() + gutter_w - 2.0, right_rect.center().y),
                        Align2::CENTER_CENTER,
                        "+",
                        num_font.clone(),
                        Color32::from_rgb(0x73, 0xC9, 0x91),
                    );
                }
                if let Some(n) = row.right_num {
                    ui.painter().text(
                        egui::pos2(right_rect.left() + gutter_w - 12.0, right_rect.center().y),
                        Align2::RIGHT_CENTER,
                        n.to_string(),
                        num_font.clone(),
                        if row.right_kind == DiffLineKind::Add {
                            Color32::from_rgb(0xCC, 0xCC, 0xCC)
                        } else {
                            Palette::LINE_NUM
                        },
                    );
                }
                if let Some(job) = jobs.1.get(idx).and_then(|j| j.as_ref()) {
                    let painter = ui
                        .painter()
                        .with_clip_rect(r_code_rect.intersect(ui.clip_rect()));
                    let galley = painter.layout_job(job.clone());
                    painter.galley(
                        egui::pos2(r_code_x, right_rect.top()),
                        galley,
                        Palette::TEXT,
                    );
                }
            }

            // Center divider
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left() + half_w, rect.top()),
                    egui::pos2(rect.left() + half_w, rect.bottom()),
                ],
                Stroke::new(1.0_f32, Palette::BORDER),
            );
        }
    });

    // Right-edge VS Code overview ruler ticks
    if total_rows > 0 && area_rect.height() > 20.0 {
        let ruler_rect = Rect::from_min_max(
            egui::pos2(area_rect.right() - ruler_w, area_rect.top()),
            area_rect.right_bottom(),
        );
        ui.painter()
            .rect_filled(ruler_rect, 0.0, Palette::BG_EDITOR);
        let h = ruler_rect.height();
        for (i, row) in rows.iter().enumerate() {
            let color = if row.left_kind == DiffLineKind::Remove
                && row.right_kind == DiffLineKind::Add
            {
                Some(Color32::from_rgb(0x73, 0xC9, 0x91))
            } else if row.left_kind == DiffLineKind::Remove {
                Some(Color32::from_rgb(0xC7, 0x4E, 0x39))
            } else if row.right_kind == DiffLineKind::Add {
                Some(Color32::from_rgb(0x73, 0xC9, 0x91))
            } else {
                None
            };
            if let Some(c) = color {
                let y = ruler_rect.top() + (i as f32 / total_rows as f32) * h;
                let tick = Rect::from_min_size(
                    egui::pos2(ruler_rect.left() + 2.0, y),
                    Vec2::new(ruler_w - 4.0, (h / total_rows as f32).max(3.0)),
                );
                ui.painter().rect_filled(tick, 0.0, c);
            }
        }
    }
}

fn draw_diagonal_hatch(ui: &Ui, rect: Rect, bg: Color32, stroke: Stroke) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, bg);
    let step = 8.0_f32;
    let h = rect.height();
    let mut x = rect.left() - h;
    while x < rect.right() + h {
        painter.line_segment(
            [egui::pos2(x, rect.bottom()), egui::pos2(x + h, rect.top())],
            stroke,
        );
        x += step;
    }
}

fn detect_indent_step(rel_path: &str, text: &str) -> usize {
    for line in text.lines().take(80) {
        if line.starts_with('\t') {
            return 2;
        }
        let spaces = line.bytes().take_while(|&b| b == b' ').count();
        if spaces == 2 {
            return 2;
        }
        if spaces == 4 {
            return 4;
        }
    }
    let ext = rel_path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" | "py" | "java" | "cs" => 4,
        _ => 2,
    }
}

fn leading_indent_columns(line: &str, tab_width: usize) -> usize {
    let mut cols = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => cols += 1,
            '\t' => cols += tab_width,
            _ => break,
        }
    }
    cols
}

fn char_index_to_line_col(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn is_ident_at_char(text: &str, char_idx: usize) -> bool {
    let is_id = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    if let Some(ch) = text.chars().nth(char_idx) {
        if is_id(ch) {
            return true;
        }
    }
    if char_idx > 0 {
        if let Some(prev) = text.chars().nth(char_idx - 1) {
            if is_id(prev) {
                return true;
            }
        }
    }
    false
}

fn draw_tab_bar(app: &mut LightCodeApp, ui: &mut Ui) {
    let mut select_idx: Option<usize> = None;
    let mut close_idx: Option<usize> = None;
    let mut close_others_idx: Option<usize> = None;
    let mut close_right_idx: Option<usize> = None;
    let mut close_all = false;
    let mut close_saved = false;
    let mut do_nav_back = false;
    let mut do_nav_fwd = false;

    let tab_bar_h = 35.0_f32;
    let actions_w = 88.0_f32;
    let can_back = app.can_nav_back();
    let can_fwd = app.can_nav_forward();
    let active_idx = app.active_tab.min(app.tabs.len().saturating_sub(1));

    egui::Frame::none().fill(Palette::BG_TAB_BAR).show(ui, |ui| {
        ui.set_min_height(tab_bar_h);
        ui.set_max_height(tab_bar_h);

        let full_rect = ui.available_rect_before_wrap();
        let bar_rect = Rect::from_min_size(full_rect.left_top(), Vec2::new(full_rect.width(), tab_bar_h));
        let tabs_rect = Rect::from_min_max(
            bar_rect.left_top(),
            egui::pos2((bar_rect.right() - actions_w).max(bar_rect.left() + 80.0), bar_rect.bottom()),
        );
        let actions_rect = Rect::from_min_max(
            egui::pos2(tabs_rect.right(), bar_rect.top()),
            bar_rect.right_bottom(),
        );

        ui.allocate_exact_size(bar_rect.size(), Sense::hover());

        // Left: horizontally scrollable tab strip
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(tabs_rect), |ui| {
            ui.set_clip_rect(tabs_rect);
            ScrollArea::horizontal()
                .id_salt("tab_bar_scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let font = FontId::proportional(12.2);

                        for (idx, tab) in app.tabs.iter().enumerate() {
                            let active = idx == app.active_tab;
                            let dirty = tab.is_dirty();
                            let title = if tab.is_diff() {
                                format!("{} (diff)", tab.title)
                            } else {
                                tab.title.clone()
                            };
                            let text_w = ui.fonts(|f| {
                                f.layout_no_wrap(title.clone(), font.clone(), Palette::TEXT)
                                    .size()
                                    .x
                            });
                            let tab_w = (text_w + 68.0).clamp(112.0, 250.0);
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(tab_w, tab_bar_h), Sense::click());
                            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

                            let bg = if active {
                                Palette::BG_TAB_ACTIVE
                            } else if resp.hovered() {
                                Palette::BG_HOVER
                            } else {
                                Palette::BG_TAB_INACTIVE
                            };
                            ui.painter().rect_filled(rect, 0.0, bg);

                            if active {
                                let top =
                                    Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), 2.0));
                                ui.painter().rect_filled(top, 0.0, Palette::ACCENT);
                            } else {
                                ui.painter().line_segment(
                                    [rect.left_bottom(), rect.right_bottom()],
                                    Stroke::new(1.0_f32, Palette::BORDER),
                                );
                            }
                            ui.painter().line_segment(
                                [rect.right_top(), rect.right_bottom()],
                                Stroke::new(1.0_f32, Palette::BORDER),
                            );

                            let icon_rect = Rect::from_center_size(
                                egui::pos2(rect.left() + 18.0, rect.center().y),
                                Vec2::splat(15.0),
                            );
                            icons::draw_file_icon(ui.painter(), icon_rect, &tab.title);

                            let close_rect = Rect::from_center_size(
                                egui::pos2(rect.right() - 16.0, rect.center().y),
                                Vec2::splat(18.0),
                            );
                            let title_clip = Rect::from_min_max(
                                egui::pos2(rect.left() + 30.0, rect.top()),
                                egui::pos2(close_rect.left() - 4.0, rect.bottom()),
                            );
                            widgets::draw_clipped_text(
                                ui,
                                title_clip,
                                egui::pos2(rect.left() + 30.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                &title,
                                font.clone(),
                                if active {
                                    Palette::TEXT_BRIGHT
                                } else {
                                    Palette::TEXT_MUTED
                                },
                            );

                            let ptr = ui.input(|i| i.pointer.hover_pos());
                            let over_close = ptr.map(|p| close_rect.contains(p)).unwrap_or(false);
                            if over_close {
                                ui.painter()
                                    .rect_filled(close_rect, Rounding::same(3.0), Palette::BG_HOVER);
                            }
                            if dirty && !over_close {
                                ui.painter()
                                    .circle_filled(close_rect.center(), 3.4, Palette::TEXT_BRIGHT);
                            } else if active || resp.hovered() {
                                ui.painter().text(
                                    close_rect.center(),
                                    Align2::CENTER_CENTER,
                                    ph::X,
                                    FontId::proportional(11.5),
                                    if over_close {
                                        Palette::TEXT_BRIGHT
                                    } else {
                                        Palette::TEXT_MUTED
                                    },
                                );
                            }

                            if resp.middle_clicked() {
                                close_idx = Some(idx);
                            } else if resp.clicked() {
                                if over_close {
                                    close_idx = Some(idx);
                                } else {
                                    select_idx = Some(idx);
                                }
                            }

                            resp.context_menu(|ui| {
                                if ui.button("Close").clicked() {
                                    close_idx = Some(idx);
                                    ui.close_menu();
                                }
                                if ui.button("Close Others").clicked() {
                                    close_others_idx = Some(idx);
                                    ui.close_menu();
                                }
                                if ui.button("Close to the Right").clicked() {
                                    close_right_idx = Some(idx);
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Close Saved").clicked() {
                                    close_saved = true;
                                    ui.close_menu();
                                }
                                if ui.button("Close All").clicked() {
                                    close_all = true;
                                    ui.close_menu();
                                }
                            });
                        }

                        let rem_w = ui.available_width();
                        if rem_w > 0.0 {
                            let (rem_r, _) =
                                ui.allocate_exact_size(Vec2::new(rem_w, tab_bar_h), Sense::hover());
                            ui.painter().line_segment(
                                [rem_r.left_bottom(), rem_r.right_bottom()],
                                Stroke::new(1.0_f32, Palette::BORDER),
                            );
                        }
                    });
                });
        });

        // Right: pinned VS Code tab bar action icons (←, →, ⋯ More Actions)
        ui.painter().line_segment(
            [actions_rect.left_bottom(), actions_rect.right_bottom()],
            Stroke::new(1.0_f32, Palette::BORDER),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(actions_rect), |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.x = 2.0;

                if nav_icon_btn(ui, ph::ARROW_LEFT, "Go Back (Alt+Left)", can_back) {
                    do_nav_back = true;
                }
                if nav_icon_btn(ui, ph::ARROW_RIGHT, "Go Forward (Alt+Right)", can_fwd) {
                    do_nav_fwd = true;
                }

                // More Actions (...) dropdown menu
                let menu_id = ui.id().with("tab_more_actions_popup");
                let (dots_rect, dots_resp) =
                    ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                let dots_resp = dots_resp.on_hover_cursor(CursorIcon::PointingHand);
                let is_open = ui.memory(|m| m.is_popup_open(menu_id));
                if dots_resp.hovered() || is_open {
                    ui.painter()
                        .rect_filled(dots_rect, Rounding::same(4.0), Palette::BG_HOVER);
                }
                ui.painter().text(
                    dots_rect.center(),
                    Align2::CENTER_CENTER,
                    ph::DOTS_THREE,
                    FontId::proportional(16.0),
                    if dots_resp.hovered() || is_open {
                        Palette::TEXT_BRIGHT
                    } else {
                        Palette::TEXT_MUTED
                    },
                );
                let dots_resp = dots_resp.on_hover_text("More Actions...");
                if dots_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(menu_id));
                }

                egui::popup::popup_below_widget(
                    ui,
                    menu_id,
                    &dots_resp,
                    egui::popup::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(195.0);
                        if menu_item_with_shortcut(ui, "Close All", "Ctrl+Shift+W") {
                            close_all = true;
                        }
                        if menu_item_with_shortcut(ui, "Close Saved", "") {
                            close_saved = true;
                        }
                        if menu_item_with_shortcut(ui, "Close Others", "") {
                            close_others_idx = Some(active_idx);
                        }
                    },
                );
            });
        });
    });

    if let Some(i) = select_idx {
        app.select_tab(i);
    }
    if let Some(i) = close_idx {
        app.close_tab(i);
    }
    if let Some(i) = close_others_idx {
        app.close_other_tabs(i);
    }
    if let Some(i) = close_right_idx {
        app.close_tabs_to_right(i);
    }
    if close_saved {
        app.close_saved_tabs();
    }
    if close_all {
        app.close_all_tabs();
    }
    if do_nav_back {
        app.nav_back();
    }
    if do_nav_fwd {
        app.nav_forward();
    }
}

fn nav_icon_btn(ui: &mut Ui, glyph: &str, tooltip: &str, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), sense);
    let resp = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(4.0), Palette::BG_HOVER);
    }
    let color = if !enabled {
        Color32::from_rgb(0x52, 0x52, 0x52)
    } else if resp.hovered() {
        Palette::TEXT_BRIGHT
    } else {
        Palette::TEXT_MUTED
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(14.0),
        color,
    );
    enabled && resp.on_hover_text(tooltip).clicked()
}

fn menu_item_with_shortcut(ui: &mut Ui, label: &str, shortcut: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(196.0), 24.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(3.0), Palette::BG_SELECTED);
    }
    ui.painter().text(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.2),
        if resp.hovered() {
            Palette::TEXT_BRIGHT
        } else {
            Palette::TEXT
        },
    );
    if !shortcut.is_empty() {
        ui.painter().text(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::proportional(11.2),
            Palette::TEXT_MUTED,
        );
    }
    resp.clicked()
}

fn draw_welcome(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(120.0);
        ui.label(
            RichText::new("lightcode")
                .size(30.0)
                .strong()
                .color(Color32::from_rgb(0x4A, 0x4A, 0x4A)),
        );
        ui.add_space(20.0);

        if app.root_path.is_none() {
            if widgets::primary_btn(ui, "Open Folder", 140.0, 32.0, true) {
                app.prompt_open_folder();
            }
            ui.add_space(20.0);
        }

        shortcut_row(ui, "Quick open file", "Ctrl + P");
        shortcut_row(ui, "Code search", "Ctrl + Shift + F");
        shortcut_row(ui, "Toggle terminal", "Ctrl + \"");
        shortcut_row(ui, "Toggle sidebar", "Ctrl + B");
        shortcut_row(ui, "Close tab", "Ctrl + W");
        shortcut_row(ui, "Toggle word wrap", "Alt + Z");
        shortcut_row(ui, "Go to definition (TS)", "Ctrl + Click");
    });
}

fn shortcut_row(ui: &mut Ui, label: &str, keys: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(270.0, 26.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        Palette::TEXT_MUTED,
    );
    let key_w = (keys.len() as f32 * 7.2 + 16.0).max(60.0);
    let key_rect = Rect::from_min_max(
        egui::pos2(rect.right() - key_w, rect.center().y - 10.0),
        egui::pos2(rect.right(), rect.center().y + 10.0),
    );
    ui.painter()
        .rect_filled(key_rect, Rounding::same(4.0), Color32::from_rgb(0x28, 0x28, 0x28));
    ui.painter().rect_stroke(
        key_rect,
        Rounding::same(4.0),
        Stroke::new(1.0_f32, Palette::BORDER_STRONG),
    );
    ui.painter().text(
        key_rect.center(),
        Align2::CENTER_CENTER,
        keys,
        FontId::monospace(11.0),
        Palette::TEXT,
    );
}
