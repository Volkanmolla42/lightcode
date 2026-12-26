use egui::{Align2, Color32, CursorIcon, FontId, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2};

use crate::model::GitChangeKind;
use crate::theme::Palette;

pub fn ghost_icon_btn(ui: &mut Ui, glyph: &str, tooltip: &str, size: f32, glyph_size: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(4.0), Palette::BG_HOVER);
    }
    let color = if resp.hovered() {
        Palette::TEXT_BRIGHT
    } else {
        Palette::TEXT_MUTED
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(glyph_size),
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn toggle_chip(ui: &mut Ui, label: &str, tooltip: &str, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
    let bg = if active {
        Palette::BG_SELECTED
    } else if resp.hovered() {
        Palette::BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(3.0), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            Rounding::same(3.0),
            Stroke::new(1.0_f32, Palette::ACCENT),
        );
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.5),
        if active || resp.hovered() {
            Palette::TEXT_BRIGHT
        } else {
            Palette::TEXT_MUTED
        },
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn primary_btn(ui: &mut Ui, label: &str, width: f32, height: f32, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(40.0), height), sense);
    let bg = if !enabled {
        Color32::from_rgb(0x28, 0x28, 0x28)
    } else if resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x00, 0x62, 0xAD)
    } else if resp.hovered() {
        Color32::from_rgb(0x1C, 0x8A, 0xE0)
    } else {
        Palette::ACCENT
    };
    let fg = if enabled {
        Palette::TEXT_BRIGHT
    } else {
        Palette::TEXT_MUTED
    };
    ui.painter().rect_filled(rect, Rounding::same(3.0), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.2),
        fg,
    );
    enabled && resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn draw_clipped_text(
    ui: &Ui,
    clip_rect: Rect,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    if clip_rect.width() <= 2.0 || clip_rect.height() <= 2.0 {
        return;
    }
    let painter = ui
        .painter()
        .with_clip_rect(clip_rect.intersect(ui.clip_rect()));
    painter.text(pos, align, text, font, color);
}

pub fn hairline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, Palette::BORDER),
    );
}

pub fn git_color(kind: GitChangeKind) -> Color32 {
    match kind {
        GitChangeKind::Modified => Palette::GIT_MODIFIED,
        GitChangeKind::Added => Palette::GIT_ADDED,
        GitChangeKind::Deleted => Palette::GIT_DELETED,
        GitChangeKind::Renamed => Palette::GIT_RENAMED,
        GitChangeKind::Untracked => Palette::GIT_UNTRACKED,
        GitChangeKind::Conflict => Palette::ERROR,
    }
}
