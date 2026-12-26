use egui::{Align, Align2, CursorIcon, FontId, Layout, Rect, Rounding, Sense, Ui, Vec2};
use egui_phosphor::regular as ph;

use crate::app::LightCodeApp;
use crate::model::SidePanel;
use crate::theme::Palette;

pub fn draw(app: &mut LightCodeApp, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(6.0);
        let total_changes = app.git_status.total_changes();

        if activity_btn(
            ui,
            ph::FILES,
            "Explorer (Ctrl+Shift+E)",
            app.sidebar_open && app.active_panel == SidePanel::Explorer,
            0,
        ) {
            toggle_panel(app, SidePanel::Explorer);
        }
        ui.add_space(4.0);
        if activity_btn(
            ui,
            ph::MAGNIFYING_GLASS,
            "Code Search (Ctrl+Shift+F)",
            app.sidebar_open && app.active_panel == SidePanel::Search,
            0,
        ) {
            toggle_panel(app, SidePanel::Search);
            if app.sidebar_open && app.active_panel == SidePanel::Search {
                app.focus_search_input = true;
            }
        }
        ui.add_space(4.0);
        if activity_btn(
            ui,
            ph::GIT_BRANCH,
            "Source Control (Ctrl+Shift+G)",
            app.sidebar_open && app.active_panel == SidePanel::Git,
            total_changes,
        ) {
            toggle_panel(app, SidePanel::Git);
            if app.sidebar_open && app.active_panel == SidePanel::Git {
                app.request_git_refresh();
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            ui.add_space(6.0);
            if activity_btn(
                ui,
                ph::TERMINAL_WINDOW,
                "Toggle Terminal (Ctrl+\")",
                app.terminal_open,
                0,
            ) {
                app.toggle_terminal();
            }
            ui.add_space(4.0);
            if activity_btn(ui, ph::FOLDER_OPEN, "Open Folder", false, 0) {
                app.prompt_open_folder();
            }
        });
    });
}

fn toggle_panel(app: &mut LightCodeApp, panel: SidePanel) {
    if app.sidebar_open && app.active_panel == panel {
        app.sidebar_open = false;
    } else {
        app.sidebar_open = true;
        app.active_panel = panel;
    }
}

fn activity_btn(ui: &mut Ui, glyph: &str, tooltip: &str, active: bool, badge: usize) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
    if resp.hovered() && !active {
        ui.painter()
            .rect_filled(rect, Rounding::same(4.0), Palette::BG_HOVER);
    }
    if active {
        let bar = Rect::from_min_size(
            egui::pos2(rect.left() - 4.0, rect.top() + 6.0),
            Vec2::new(2.0, rect.height() - 12.0),
        );
        ui.painter().rect_filled(bar, 1.0, Palette::ACCENT);
    }
    let color = if active || resp.hovered() {
        Palette::TEXT_BRIGHT
    } else {
        Palette::TEXT_MUTED
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(21.0),
        color,
    );

    if badge > 0 {
        let text = if badge > 99 { "99+".to_string() } else { badge.to_string() };
        let center = egui::pos2(rect.right() - 7.0, rect.bottom() - 8.0);
        ui.painter().circle_filled(center, 8.0, Palette::ACCENT);
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(9.5),
            Palette::TEXT_BRIGHT,
        );
    }

    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}
