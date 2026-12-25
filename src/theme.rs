use egui::{Color32, Margin, Rounding, Stroke, Style, Visuals};

/// VS Code Dark+ inspired color palette.
pub struct Palette;

impl Palette {
    pub const BG_EDITOR: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
    pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x25, 0x25, 0x26);
    pub const BG_ACTIVITY: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
    pub const BG_TAB_BAR: Color32 = Color32::from_rgb(0x25, 0x25, 0x26);
    pub const BG_TAB_INACTIVE: Color32 = Color32::from_rgb(0x2D, 0x2D, 0x2D);
    pub const BG_TAB_ACTIVE: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
    pub const BG_INPUT: Color32 = Color32::from_rgb(0x3C, 0x3C, 0x3C);
    pub const BG_HOVER: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x2E);
    pub const BG_SELECTED: Color32 = Color32::from_rgb(0x09, 0x47, 0x71);
    pub const BG_TERMINAL: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_STATUSBAR: Color32 = Color32::from_rgb(0x00, 0x7A, 0xCC);
    pub const BG_MODAL: Color32 = Color32::from_rgb(0x25, 0x25, 0x26);

    pub const BORDER: Color32 = Color32::from_rgb(0x3C, 0x3C, 0x3C);
    pub const ACCENT: Color32 = Color32::from_rgb(0x00, 0x7A, 0xCC);
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x1B, 0x8F, 0xDF);

    pub const TEXT: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
    pub const TEXT_BRIGHT: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub const LINE_NUM: Color32 = Color32::from_rgb(0x85, 0x85, 0x85);
    pub const MATCH_BG: Color32 = Color32::from_rgba_premultiplied(0x9A, 0x62, 0x1C, 0x90);
    pub const LINE_HIGHLIGHT: Color32 = Color32::from_rgba_premultiplied(0x26, 0x4F, 0x78, 0x55);

    pub const GIT_MODIFIED: Color32 = Color32::from_rgb(0xE2, 0xC0, 0x8D);
    pub const GIT_ADDED: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);
    pub const GIT_DELETED: Color32 = Color32::from_rgb(0xC7, 0x4E, 0x39);
    pub const GIT_UNTRACKED: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);
    pub const GIT_RENAMED: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);

    pub const DIFF_ADD_BG: Color32 = Color32::from_rgb(0x1F, 0x36, 0x22);
    pub const DIFF_ADD_TEXT: Color32 = Color32::from_rgb(0xA6, 0xE3, 0xA1);
    pub const DIFF_DEL_BG: Color32 = Color32::from_rgb(0x3D, 0x1E, 0x1E);
    pub const DIFF_DEL_TEXT: Color32 = Color32::from_rgb(0xF3, 0x8B, 0xA8);
    pub const DIFF_HUNK_BG: Color32 = Color32::from_rgb(0x1E, 0x2D, 0x3D);
    pub const DIFF_HUNK_TEXT: Color32 = Color32::from_rgb(0x7F, 0xB8, 0xF5);

    pub const ERROR: Color32 = Color32::from_rgb(0xF1, 0x4C, 0x4C);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Palette::BG_EDITOR;
    visuals.window_fill = Palette::BG_MODAL;
    visuals.extreme_bg_color = Palette::BG_INPUT;
    visuals.faint_bg_color = Palette::BG_HOVER;
    visuals.window_stroke = Stroke::new(1.0_f32, Palette::BORDER);
    visuals.window_rounding = Rounding::same(4.0);
    visuals.selection.bg_fill = Palette::BG_SELECTED;
    visuals.selection.stroke = Stroke::new(1.0_f32, Palette::ACCENT);
    visuals.override_text_color = Some(Palette::TEXT);

    visuals.widgets.noninteractive.bg_fill = Palette::BG_SIDEBAR;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(0.5_f32, Palette::BORDER);

    visuals.widgets.inactive.bg_fill = Palette::BG_INPUT;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT);
    visuals.widgets.inactive.rounding = Rounding::same(3.0);

    visuals.widgets.hovered.bg_fill = Palette::BG_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT_BRIGHT);
    visuals.widgets.hovered.rounding = Rounding::same(3.0);

    visuals.widgets.active.bg_fill = Palette::BG_SELECTED;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT_BRIGHT);
    visuals.widgets.active.rounding = Rounding::same(3.0);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(6.0, 3.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = Margin::same(8.0);
    style.spacing.scroll.bar_width = 8.0;
    ctx.set_style(style);
}
