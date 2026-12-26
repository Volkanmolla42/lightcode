use std::path::PathBuf;

use egui::{
    Align2, Color32, FontId, Key, Order, Rect, RichText, Rounding, ScrollArea, Sense, TextEdit,
    Vec2, Window,
};

use crate::app::LightCodeApp;
use crate::model::FileEntry;
use crate::services::fs as fs_svc;
use crate::theme::Palette;
use crate::ui::{icons, widgets};

pub fn draw(app: &mut LightCodeApp, ctx: &egui::Context) {
    if !app.quick_open_visible {
        return;
    }

    let mut scored: Vec<(i32, &FileEntry)> = app
        .workspace_files
        .iter()
        .filter_map(|entry| {
            let s = fs_svc::fuzzy_match(&app.quick_open_query, &entry.rel_path)?;
            Some((s, entry))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.truncate(40);

    if app.quick_open_selected >= scored.len() {
        app.quick_open_selected = 0;
    }

    let mut open_choice: Option<(PathBuf, String)> = None;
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
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 48.0))
        .fixed_size(Vec2::new(560.0, 360.0))
        .show(ctx, |ui| {
            let modal_w = ui.available_width();
            let resp = ui.add(
                TextEdit::singleline(&mut app.quick_open_query)
                    .hint_text("Search files by name...")
                    .desired_width(modal_w - 4.0)
                    .font(FontId::proportional(13.5)),
            );
            if app.focus_quick_open {
                resp.request_focus();
                app.focus_quick_open = false;
            }
            ui.add_space(4.0);
            widgets::hairline(ui);
            ui.add_space(4.0);

            if scored.is_empty() {
                ui.label(RichText::new("No matching files").size(12.0).color(Palette::TEXT_MUTED));
            } else {
                ScrollArea::vertical()
                    .id_salt("quick_open_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, (_, entry)) in scored.iter().enumerate() {
                            let selected = idx == app.quick_open_selected;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(modal_w, 26.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let bg = if selected {
                                Palette::BG_SELECTED
                            } else if resp.hovered() {
                                Palette::BG_HOVER
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, Rounding::same(4.0), bg);

                            let icon_rect = Rect::from_center_size(
                                egui::pos2(rect.left() + 14.0, rect.center().y),
                                Vec2::splat(15.0),
                            );
                            icons::draw_file_icon(ui.painter(), icon_rect, &entry.name);

                            let split_x = rect.left() + (rect.width() * 0.45);
                            let name_clip = Rect::from_min_max(
                                egui::pos2(rect.left() + 28.0, rect.top()),
                                egui::pos2(split_x - 6.0, rect.bottom()),
                            );
                            widgets::draw_clipped_text(
                                ui,
                                name_clip,
                                egui::pos2(rect.left() + 28.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                &entry.name,
                                FontId::proportional(12.5),
                                if selected { Palette::TEXT_BRIGHT } else { Palette::TEXT },
                            );

                            let path_clip = Rect::from_min_max(
                                egui::pos2(split_x, rect.top()),
                                egui::pos2(rect.right() - 8.0, rect.bottom()),
                            );
                            widgets::draw_clipped_text(
                                ui,
                                path_clip,
                                egui::pos2(rect.right() - 8.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                &entry.rel_path,
                                FontId::proportional(11.2),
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
