use egui::{Align2, Color32, Key, Order, RichText, ScrollArea, Sense, TextEdit, Vec2, Window};

use crate::app::LightCodeApp;
use crate::fs_ops;
use crate::theme::Palette;

pub fn draw_quick_open(app: &mut LightCodeApp, ctx: &egui::Context) {
    if !app.quick_open_visible {
        return;
    }

    let mut scored: Vec<(i32, &crate::types::FileEntry)> = app
        .workspace_files
        .iter()
        .filter_map(|entry| {
            let s = fs_ops::fuzzy_match(&app.quick_open_query, &entry.rel_path)?;
            Some((s, entry))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.truncate(40);

    if app.quick_open_selected >= scored.len() {
        app.quick_open_selected = 0;
    }

    let mut open_choice: Option<(std::path::PathBuf, String)> = None;
    let mut close_modal = false;

    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            close_modal = true;
        }
        if i.key_pressed(Key::ArrowDown) && !scored.is_empty() {
            app.quick_open_selected = (app.quick_open_selected + 1) % scored.len();
        }
        if i.key_pressed(Key::ArrowUp) && !scored.is_empty() {
            app.quick_open_selected = if app.quick_open_selected == 0 {
                scored.len() - 1
            } else {
                app.quick_open_selected - 1
            };
        }
        if i.key_pressed(Key::Enter) {
            if let Some((_, entry)) = scored.get(app.quick_open_selected) {
                open_choice = Some((entry.path.clone(), entry.rel_path.clone()));
            }
        }
    });

    Window::new("Quick Open")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
        .fixed_size(Vec2::new(560.0, 360.0))
        .show(ctx, |ui| {
            let resp = ui.add(
                TextEdit::singleline(&mut app.quick_open_query)
                    .hint_text("Type file name to open... (Esc to close)")
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::monospace(13.5)),
            );
            if app.focus_quick_open {
                resp.request_focus();
                app.focus_quick_open = false;
            }
            ui.separator();

            if scored.is_empty() {
                ui.label(RichText::new("No matching files.").color(Palette::TEXT_MUTED));
            } else {
                ScrollArea::vertical()
                    .id_salt("quick_open_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, (_, entry)) in scored.iter().enumerate() {
                            let selected = idx == app.quick_open_selected;
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 24.0),
                                Sense::click(),
                            );
                            let bg = if selected {
                                Palette::BG_SELECTED
                            } else if resp.hovered() {
                                Palette::BG_HOVER
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, 3.0, bg);
                            ui.painter().text(
                                egui::pos2(rect.left() + 8.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                &entry.name,
                                egui::FontId::monospace(12.5),
                                if selected { Palette::TEXT_BRIGHT } else { Palette::TEXT },
                            );
                            ui.painter().text(
                                egui::pos2(rect.right() - 8.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                &entry.rel_path,
                                egui::FontId::monospace(11.0),
                                Palette::TEXT_MUTED,
                            );
                            if resp.clicked() {
                                open_choice = Some((entry.path.clone(), entry.rel_path.clone()));
                            }
                        }
                    });
            }
        });

    if let Some((path, rel)) = open_choice {
        app.open_file(path, rel, None);
        app.quick_open_visible = false;
    } else if close_modal {
        app.quick_open_visible = false;
    }
}
