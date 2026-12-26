use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use egui::{
    Align, Align2, FontId, Layout, Rect, RichText, Rounding, ScrollArea, Sense, TextEdit, Ui, Vec2,
};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::theme::Palette;
use crate::ui::{icons, widgets};

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
    let panel_w = ui.available_width().max(140.0);

    ui.horizontal(|ui| {
        ui.label(RichText::new("Code Search").size(12.0).color(Palette::TEXT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if widgets::ghost_icon_btn(ui, ph::ARROWS_IN_LINE_VERTICAL, "Collapse / Expand All", 22.0, 14.5) {
                app.collapse_all_search_files();
            }
            if widgets::ghost_icon_btn(ui, ph::X, "Clear Results", 22.0, 13.5) {
                app.clear_search();
            }
            if widgets::ghost_icon_btn(ui, ph::ARROW_CLOCKWISE, "Refresh Search", 22.0, 14.0) {
                app.request_search();
            }
        });
    });
    ui.add_space(2.0);
    widgets::hairline(ui);
    ui.add_space(6.0);

    let mut trigger_search = false;
    let mut replace_paths: Option<Vec<PathBuf>> = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let (chev_r, chev_resp) = ui.allocate_exact_size(Vec2::new(14.0, 22.0), Sense::click());
        let chev_resp = chev_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        icons::draw_chevron(
            ui.painter(),
            chev_r.center(),
            app.search_replace_open,
            Palette::TEXT_MUTED,
        );
        if chev_resp.on_hover_text("Toggle Replace").clicked() {
            app.search_replace_open = !app.search_replace_open;
        }

        let input_w = (panel_w - 102.0).max(56.0);
        let resp = ui.add(
            TextEdit::singleline(&mut app.search_query)
                .hint_text("Search")
                .desired_width(input_w),
        );
        if app.focus_search_input {
            resp.request_focus();
            app.focus_search_input = false;
        }
        if (resp.lost_focus() || resp.has_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger_search = true;
        }

        if widgets::toggle_chip(ui, "Aa", "Match Case", app.search_case_sensitive) {
            app.search_case_sensitive = !app.search_case_sensitive;
            if !app.search_query.is_empty() {
                trigger_search = true;
            }
        }
        if widgets::toggle_chip(ui, "ab", "Match Whole Word", app.search_whole_word) {
            app.search_whole_word = !app.search_whole_word;
            if !app.search_query.is_empty() {
                trigger_search = true;
            }
        }
        if widgets::toggle_chip(ui, ".*", "Use Regular Expression", app.search_regex) {
            app.search_regex = !app.search_regex;
            if !app.search_query.is_empty() {
                trigger_search = true;
            }
        }
    });

    if app.search_replace_open {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.add_space(17.0);
            let input_w = (panel_w - 78.0).max(56.0);
            ui.add(
                TextEdit::singleline(&mut app.search_replace_query)
                    .hint_text("Replace")
                    .desired_width(input_w),
            );
            if widgets::toggle_chip(ui, "AB", "Preserve Case", app.search_preserve_case) {
                app.search_preserve_case = !app.search_preserve_case;
            }
            if !app.search_results.is_empty()
                && widgets::ghost_icon_btn(ui, ph::SWAP, "Replace All", 22.0, 14.5)
            {
                let unique: Vec<PathBuf> = app
                    .search_results
                    .iter()
                    .map(|m| m.path.clone())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .collect();
                replace_paths = Some(unique);
            }
        });
    }

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::ghost_icon_btn(ui, ph::DOTS_THREE, "Include / Exclude Filters", 20.0, 14.0) {
                app.search_details_open = !app.search_details_open;
            }
        });
    });

    if app.search_details_open {
        let full_w = (panel_w - 8.0).max(60.0);
        ui.label(RichText::new("Files to include").size(11.0).color(Palette::TEXT_MUTED));
        let inc = ui.add(
            TextEdit::singleline(&mut app.search_include_glob)
                .hint_text("e.g. *.rs, src/**")
                .desired_width(full_w),
        );
        if (inc.lost_focus() || inc.has_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger_search = true;
        }
        ui.label(RichText::new("Files to exclude").size(11.0).color(Palette::TEXT_MUTED));
        let exc = ui.add(
            TextEdit::singleline(&mut app.search_exclude_glob)
                .hint_text("e.g. target, dist")
                .desired_width(full_w),
        );
        if (exc.lost_focus() || exc.has_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger_search = true;
        }
        ui.add_space(4.0);
    }

    if trigger_search {
        app.request_search();
    }

    if let Some(err) = &app.search_error {
        ui.label(RichText::new(err).size(11.5).color(Palette::ERROR));
    } else if !app.search_results.is_empty() {
        let file_count = app
            .search_results
            .iter()
            .map(|m| m.rel_path.as_str())
            .collect::<HashSet<_>>()
            .len();
        let suffix = if app.search_truncated { " (capped)" } else { "" };
        ui.label(
            RichText::new(format!(
                "{} results in {} files{suffix}",
                app.search_results.len(),
                file_count
            ))
            .size(11.0)
            .color(Palette::TEXT_MUTED),
        );
    }

    ui.add_space(4.0);

    let mut grouped: Vec<(String, PathBuf, Vec<(usize, String)>)> = Vec::new();
    let mut index_by_rel: HashMap<String, usize> = HashMap::new();
    for m in &app.search_results {
        if let Some(&idx) = index_by_rel.get(&m.rel_path) {
            grouped[idx].2.push((m.line_number, m.line_text.clone()));
        } else {
            let idx = grouped.len();
            index_by_rel.insert(m.rel_path.clone(), idx);
            grouped.push((
                m.rel_path.clone(),
                m.path.clone(),
                vec![(m.line_number, m.line_text.clone())],
            ));
        }
    }

    let mut jump: Option<(PathBuf, String, usize)> = None;
    let mut toggle_group: Option<String> = None;
    let needle_lower = app.search_query.trim().to_lowercase();

    ScrollArea::vertical()
        .id_salt("search_results_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(panel_w);
            for (rel_path, abs_path, lines) in &grouped {
                let collapsed = app.search_collapsed_files.contains(rel_path);
                let filename = rel_path.rsplit('/').next().unwrap_or(rel_path);

                let (hrect, hresp) = ui.allocate_exact_size(Vec2::new(panel_w, 22.0), Sense::click());
                let hresp = hresp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if hresp.hovered() {
                    ui.painter()
                        .rect_filled(hrect, Rounding::same(3.0), Palette::BG_HOVER);
                }
                icons::draw_chevron(
                    ui.painter(),
                    egui::pos2(hrect.left() + 7.0, hrect.center().y),
                    !collapsed,
                    Palette::TEXT_MUTED,
                );
                let icon_rect = Rect::from_center_size(
                    egui::pos2(hrect.left() + 22.0, hrect.center().y),
                    Vec2::splat(15.0),
                );
                icons::draw_file_icon(ui.painter(), icon_rect, filename);

                let text_clip = Rect::from_min_max(
                    egui::pos2(hrect.left() + 34.0, hrect.top()),
                    egui::pos2((hrect.right() - 28.0).max(hrect.left() + 40.0), hrect.bottom()),
                );
                widgets::draw_clipped_text(
                    ui,
                    text_clip,
                    egui::pos2(hrect.left() + 34.0, hrect.center().y),
                    Align2::LEFT_CENTER,
                    filename,
                    FontId::proportional(12.4),
                    Palette::TEXT_BRIGHT,
                );

                let badge_c = egui::pos2(hrect.right() - 12.0, hrect.center().y);
                ui.painter().circle_filled(badge_c, 8.0, Palette::BG_INPUT);
                ui.painter().text(
                    badge_c,
                    Align2::CENTER_CENTER,
                    lines.len().to_string(),
                    FontId::proportional(10.0),
                    Palette::TEXT,
                );
                if hresp.on_hover_text(rel_path).clicked() {
                    toggle_group = Some(rel_path.clone());
                }

                if !collapsed {
                    for (line_num, line_text) in lines {
                        let preview = line_text.trim();
                        let (lrect, lresp) =
                            ui.allocate_exact_size(Vec2::new(panel_w, 20.0), Sense::click());
                        let lresp = lresp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if lresp.hovered() {
                            ui.painter()
                                .rect_filled(lrect, Rounding::same(3.0), Palette::BG_HOVER);
                        }
                        let job = build_match_job(*line_num, preview, &needle_lower, app.search_regex);
                        let line_clip = Rect::from_min_max(
                            egui::pos2(lrect.left() + 24.0, lrect.top()),
                            egui::pos2(lrect.right() - 6.0, lrect.bottom()),
                        );
                        let p = ui.painter().with_clip_rect(line_clip.intersect(ui.clip_rect()));
                        let galley = p.layout_job(job);
                        p.galley(egui::pos2(lrect.left() + 24.0, lrect.top() + 3.0), galley, Palette::TEXT);

                        if lresp.on_hover_text(preview).clicked() {
                            jump = Some((abs_path.clone(), rel_path.clone(), *line_num));
                        }
                    }
                }
            }
        });

    if let Some(rel) = toggle_group {
        if app.search_collapsed_files.contains(&rel) {
            app.search_collapsed_files.remove(&rel);
        } else {
            app.search_collapsed_files.insert(rel);
        }
    }
    if let Some(paths) = replace_paths {
        app.run_replace_in_paths(paths);
    }
    if let Some((path, rel, line)) = jump {
        app.open_file(path, rel, Some(line));
    }
}

fn build_match_job(
    line_num: usize,
    preview: &str,
    needle_lower: &str,
    is_regex: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let base_fmt = egui::TextFormat {
        font_id: FontId::monospace(11.2),
        color: Palette::TEXT,
        ..Default::default()
    };
    job.append(
        &format!("{line_num}: "),
        0.0,
        egui::TextFormat {
            font_id: FontId::monospace(11.0),
            color: Palette::TEXT_MUTED,
            ..Default::default()
        },
    );
    let short: String = preview.chars().take(90).collect();
    if !needle_lower.is_empty() && !is_regex {
        let lower_s = short.to_lowercase();
        if let Some(pos) = lower_s.find(needle_lower) {
            let end = (pos + needle_lower.len()).min(short.len());
            if short.is_char_boundary(pos) && short.is_char_boundary(end) {
                job.append(&short[..pos], 0.0, base_fmt.clone());
                job.append(
                    &short[pos..end],
                    0.0,
                    egui::TextFormat {
                        font_id: FontId::monospace(11.2),
                        color: Palette::TEXT_BRIGHT,
                        background: Palette::MATCH_BG,
                        ..Default::default()
                    },
                );
                job.append(&short[end..], 0.0, base_fmt);
                return job;
            }
        }
    }
    job.append(&short, 0.0, base_fmt);
    job
}
