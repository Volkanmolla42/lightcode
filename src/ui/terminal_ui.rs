use egui::{Align, FontId, Key, Layout, RichText, ScrollArea, TextEdit, Ui};

use crate::app::LightCodeApp;
use crate::theme::Palette;

pub fn draw_terminal(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("TERMINAL  (PowerShell)")
                .size(11.0)
                .strong()
                .color(Palette::TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("×").on_hover_text("Hide Terminal").clicked() {
                app.terminal_open = false;
            }
            if ui.small_button("Clear").clicked() {
                app.terminal.clear();
            }
            if ui.small_button("Restart").clicked() {
                let cwd = app
                    .root_path
                    .clone()
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                app.terminal.start(&cwd);
            }
        });
    });
    ui.separator();

    let lines_snapshot = app
        .terminal
        .output_lines
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default();

    let available_h = (ui.available_height() - 30.0).max(40.0);
    let mut scroll = ScrollArea::vertical()
        .id_salt("terminal_output_scroll")
        .max_height(available_h)
        .auto_shrink([false, false]);
    if app.terminal.scroll_to_bottom {
        scroll = scroll.stick_to_bottom(true);
        app.terminal.scroll_to_bottom = false;
    }

    scroll.show(ui, |ui| {
        let font = FontId::monospace(12.5);
        for line in &lines_snapshot {
            let color = if line.starts_with("[err]") || line.starts_with("[error]") {
                Palette::ERROR
            } else if line.starts_with("PS>") || line.starts_with("PS ") {
                Palette::ACCENT_HOVER
            } else {
                Palette::TEXT
            };
            ui.label(RichText::new(line).font(font.clone()).color(color));
        }
    });

    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("PS>").monospace().size(12.5).color(Palette::ACCENT_HOVER));
        let resp = ui.add(
            TextEdit::singleline(&mut app.terminal.input)
                .hint_text("Type PowerShell command and press Enter...")
                .desired_width(f32::INFINITY)
                .font(FontId::monospace(12.5)),
        );
        if app.focus_terminal_input {
            resp.request_focus();
            app.focus_terminal_input = false;
        }
        if resp.has_focus() {
            if ui.input(|i| i.key_pressed(Key::ArrowUp)) && !app.terminal.history.is_empty() {
                let next_idx = match app.terminal.history_index {
                    None => app.terminal.history.len() - 1,
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                app.terminal.history_index = Some(next_idx);
                app.terminal.input = app.terminal.history[next_idx].clone();
            }
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                if let Some(i) = app.terminal.history_index {
                    if i + 1 < app.terminal.history.len() {
                        app.terminal.history_index = Some(i + 1);
                        app.terminal.input = app.terminal.history[i + 1].clone();
                    } else {
                        app.terminal.history_index = None;
                        app.terminal.input.clear();
                    }
                }
            }
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let cmd = std::mem::take(&mut app.terminal.input);
            app.terminal.send_command(&cmd);
            resp.request_focus();
        }
    });
}
