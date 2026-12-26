use egui::{
    Color32, FontData, FontDefinitions, FontFamily, Margin, Rounding, Stroke, Style, Visuals,
};

/// Authentic VS Code Dark Modern color palette.
pub struct Palette;

impl Palette {
    pub const BG_EDITOR: Color32 = Color32::from_rgb(0x1F, 0x1F, 0x1F);
    pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_ACTIVITY: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_TAB_BAR: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_TAB_INACTIVE: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_TAB_ACTIVE: Color32 = Color32::from_rgb(0x1F, 0x1F, 0x1F);
    pub const BG_INPUT: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
    pub const BG_HOVER: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x2E);
    pub const BG_SELECTED: Color32 = Color32::from_rgb(0x04, 0x39, 0x5E);
    pub const BG_TERMINAL: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_STATUSBAR: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const BG_MODAL: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);

    pub const BORDER: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
    pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x3C, 0x3C, 0x3C);
    pub const ACCENT: Color32 = Color32::from_rgb(0x00, 0x78, 0xD4);
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x37, 0x94, 0xFF);

    pub const TEXT: Color32 = Color32::from_rgb(0xCC, 0xCC, 0xCC);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8B, 0x94, 0x9E);
    pub const TEXT_BRIGHT: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub const LINE_NUM: Color32 = Color32::from_rgb(0x6E, 0x76, 0x81);
    pub const MATCH_BG: Color32 = Color32::from_rgba_premultiplied(0x9E, 0x6A, 0x03, 0x90);

    pub const GIT_MODIFIED: Color32 = Color32::from_rgb(0xE2, 0xC0, 0x8D);
    pub const GIT_ADDED: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);
    pub const GIT_DELETED: Color32 = Color32::from_rgb(0xC7, 0x4E, 0x39);
    pub const GIT_UNTRACKED: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);
    pub const GIT_RENAMED: Color32 = Color32::from_rgb(0x73, 0xC9, 0x91);

    pub const DIFF_ADD_BG: Color32 = Color32::from_rgb(0x1D, 0x33, 0x23);
    pub const DIFF_ADD_TEXT: Color32 = Color32::from_rgb(0xB5, 0xCE, 0xA8);
    pub const DIFF_DEL_BG: Color32 = Color32::from_rgb(0x3F, 0x1E, 0x1E);
    pub const DIFF_DEL_TEXT: Color32 = Color32::from_rgb(0xF4, 0x87, 0x71);
    pub const DIFF_HUNK_BG: Color32 = Color32::from_rgb(0x1D, 0x2B, 0x3A);
    pub const DIFF_HUNK_TEXT: Color32 = Color32::from_rgb(0x56, 0x9C, 0xD6);

    pub const ERROR: Color32 = Color32::from_rgb(0xF8, 0x51, 0x49);
}

fn load_system_fonts(fonts: &mut FontDefinitions) {
    for path in [r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf"] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("win_ui".to_string(), FontData::from_owned(bytes));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "win_ui".to_string());
            }
            break;
        }
    }

    for path in [
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\CascadiaMono.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("win_mono".to_string(), FontData::from_owned(bytes));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "win_mono".to_string());
            }
            break;
        }
    }
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    load_system_fonts(&mut fonts);
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = Palette::BG_EDITOR;
    visuals.window_fill = Palette::BG_MODAL;
    visuals.extreme_bg_color = Palette::BG_INPUT;
    visuals.faint_bg_color = Palette::BG_HOVER;
    visuals.window_stroke = Stroke::new(1.0_f32, Palette::BORDER_STRONG);
    visuals.window_rounding = Rounding::same(6.0);
    visuals.menu_rounding = Rounding::same(5.0);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 14.0,
        spread: 0.0,
        color: Color32::from_black_alpha(120),
    };
    visuals.selection.bg_fill = Color32::from_rgb(0x26, 0x4F, 0x78);
    visuals.selection.stroke = Stroke::new(1.0_f32, Palette::ACCENT);
    visuals.override_text_color = Some(Palette::TEXT);

    visuals.widgets.noninteractive.bg_fill = Palette::BG_SIDEBAR;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Palette::BORDER);

    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT);
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.rounding = Rounding::same(3.0);

    visuals.widgets.hovered.bg_fill = Palette::BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = Palette::BG_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT_BRIGHT);
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.rounding = Rounding::same(3.0);

    visuals.widgets.active.bg_fill = Palette::BG_SELECTED;
    visuals.widgets.active.weak_bg_fill = Palette::BG_SELECTED;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT_BRIGHT);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, Palette::ACCENT);
    visuals.widgets.active.rounding = Rounding::same(3.0);

    visuals.widgets.open.bg_fill = Palette::BG_HOVER;
    visuals.widgets.open.weak_bg_fill = Palette::BG_HOVER;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, Palette::TEXT_BRIGHT);
    visuals.widgets.open.bg_stroke = Stroke::NONE;
    visuals.widgets.open.rounding = Rounding::same(3.0);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(6.0, 3.0);
    style.spacing.button_padding = egui::vec2(6.0, 3.0);
    style.spacing.menu_margin = Margin::same(6.0);
    style.spacing.window_margin = Margin::same(8.0);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}
