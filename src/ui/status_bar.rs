use egui::{Align, CursorIcon, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::services::tsserver::TsServerState;
use crate::theme::Palette;

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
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
            ui.label(RichText::new(text).size(11.5).color(Palette::TEXT));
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
                RichText::new("Ctrl+P: Open  |  Ctrl+\": Terminal  |  Ctrl+B: Sidebar")
                    .size(11.0)
                    .color(Palette::TEXT_MUTED),
            );
        });
    });
}
