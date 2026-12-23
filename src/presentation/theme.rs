use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

pub const BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x1c);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x24);
pub const BG_INSET: Color32 = Color32::from_rgb(0x0f, 0x0f, 0x15);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x13, 0x13, 0x1b);

pub const BORDER: Color32 = Color32::from_rgba_premultiplied(23, 23, 23, 23);
pub const BORDER_ACCENT: Color32 = Color32::from_rgba_premultiplied(47, 56, 70, 71);

pub const TEXT: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xa1, 0xa1, 0xb5);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x6c, 0x6c, 0x80);

pub const ACCENT: Color32 = Color32::from_rgb(0xa8, 0xc7, 0xfa);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xc5, 0xdb, 0xff);
pub const ACCENT_TEXT_ON: Color32 = Color32::from_rgb(0x0f, 0x12, 0x18);

pub const OK: Color32 = Color32::from_rgb(0x7e, 0xe7, 0x87);
pub const WARN: Color32 = Color32::from_rgb(0xf0, 0xb8, 0x6e);
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = BG_ELEVATED;
    visuals.extreme_bg_color = BG_INSET;
    visuals.faint_bg_color = BG_ELEVATED;
    visuals.code_bg_color = BG_INSET;
    visuals.override_text_color = Some(TEXT);

    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_ACCENT);
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0xa8, 0xc7, 0xfa, 42);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    let set_zero =
        |w: &mut egui::style::WidgetVisuals, fill: Color32, stroke: Color32, fg: Color32| {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0_f32, stroke);
            w.fg_stroke = Stroke::new(1.0_f32, fg);
            w.corner_radius = CornerRadius::ZERO;
            w.expansion = 0.0;
        };

    set_zero(
        &mut visuals.widgets.noninteractive,
        BG_ELEVATED,
        BORDER,
        TEXT_SECONDARY,
    );
    set_zero(&mut visuals.widgets.inactive, BG_INSET, BORDER, TEXT);
    set_zero(
        &mut visuals.widgets.hovered,
        Color32::from_rgb(0x22, 0x22, 0x30),
        BORDER_ACCENT,
        TEXT,
    );
    set_zero(
        &mut visuals.widgets.active,
        Color32::from_rgb(0x27, 0x2a, 0x3c),
        ACCENT,
        TEXT,
    );
    set_zero(&mut visuals.widgets.open, BG_ELEVATED, BORDER_ACCENT, TEXT);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.indent = 16.0;

    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(18.0, FontFamily::Monospace));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(12.5, FontFamily::Monospace));
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.0, FontFamily::Monospace),
    );
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(11.5, FontFamily::Monospace));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(10.5, FontFamily::Monospace));

    ctx.set_style(style);

    load_optional_mono_font(ctx);
}

fn load_optional_mono_font(ctx: &egui::Context) {
    let candidates = [
        "assets/fonts/BerkeleyMono-Regular.ttf",
        "assets/fonts/IBMPlexMono-Regular.ttf",
    ];

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cosmic_mono".to_owned(),
                egui::FontData::from_owned(bytes).into(),
            );
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "cosmic_mono".to_owned());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "cosmic_mono".to_owned());
            ctx.set_fonts(fonts);
            break;
        }
    }
}
