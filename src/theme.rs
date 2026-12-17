use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

// SpiredmSecure — crimson-on-black theme (flat, high-contrast, reference style)
pub const BG_VOID: Color32 = Color32::from_rgb(8, 8, 10);
pub const BG_BASE: Color32 = Color32::from_rgb(11, 11, 13);
pub const SURFACE: Color32 = Color32::from_rgb(18, 18, 21);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(25, 25, 29);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(31, 31, 36);
pub const BORDER: Color32 = Color32::from_rgb(37, 37, 43);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(26, 26, 31);
pub const GLASS_HIGHLIGHT: Color32 = Color32::from_rgb(22, 22, 26);
pub const GLASS_BORDER: Color32 = Color32::from_rgb(37, 37, 43);
pub const GLASS_INNER_GLOW: Color32 = Color32::from_rgb(20, 20, 24);

pub const MAROON_DEEP: Color32 = Color32::from_rgb(24, 10, 13);
pub const MAROON: Color32 = Color32::from_rgb(48, 15, 22);
pub const ACCENT: Color32 = Color32::from_rgb(236, 28, 62);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(186, 20, 46);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(255, 105, 128);
pub const TEXT: Color32 = Color32::from_rgb(245, 245, 247);
pub const MUTED: Color32 = Color32::from_rgb(142, 142, 152);
pub const DIM: Color32 = Color32::from_rgb(96, 96, 107);
pub const DANGER: Color32 = Color32::from_rgb(255, 59, 84);
pub const WARNING: Color32 = Color32::from_rgb(255, 176, 32);
pub const INFO: Color32 = Color32::from_rgb(96, 190, 255);
pub const GREEN: Color32 = Color32::from_rgb(72, 220, 128);

pub fn display_family() -> FontFamily {
    FontFamily::Name(Arc::from("display"))
}

pub fn nav_family() -> FontFamily {
    FontFamily::Name(Arc::from("nav"))
}

pub fn display(size: f32) -> FontId {
    FontId::new(size, display_family())
}

pub fn nav(size: f32) -> FontId {
    FontId::new(size, nav_family())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn setup(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::ThemePreference::Dark);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_BASE;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG_VOID;
    visuals.faint_bg_color = SURFACE_ELEVATED;
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = 8.into();
    visuals.menu_corner_radius = 6.into();

    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.corner_radius = 4.into();

    visuals.widgets.inactive.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = 4.into();

    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(70, 70, 80));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.corner_radius = 4.into();

    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.corner_radius = 4.into();

    visuals.widgets.open.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT_DIM);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.corner_radius = 4.into();

    ctx.set_visuals(visuals);

    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(0);
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
        style.interaction.selectable_labels = false;
        style.text_styles.insert(TextStyle::Body, body(13.0));
        style.text_styles.insert(TextStyle::Button, body(13.0));
        style.text_styles.insert(TextStyle::Small, body(11.5));
        style.text_styles.insert(TextStyle::Heading, display(28.0));
        style.text_styles.insert(TextStyle::Monospace, mono(12.5));
    });
}

fn load_font(bytes: &'static [u8]) -> Arc<FontData> {
    Arc::new(FontData::from_static(bytes))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Display / nav: Barlow Condensed (heavy italic, like the reference launcher)
    fonts.font_data.insert(
        "cond_xbi".to_string(),
        load_font(include_bytes!(
            "../assets/fonts/BarlowCondensed-ExtraBoldItalic.ttf"
        )),
    );
    fonts.font_data.insert(
        "cond_bi".to_string(),
        load_font(include_bytes!(
            "../assets/fonts/BarlowCondensed-BoldItalic.ttf"
        )),
    );
    fonts.font_data.insert(
        "cond_sbi".to_string(),
        load_font(include_bytes!(
            "../assets/fonts/BarlowCondensed-SemiBoldItalic.ttf"
        )),
    );
    fonts.font_data.insert(
        "cond_mi".to_string(),
        load_font(include_bytes!(
            "../assets/fonts/BarlowCondensed-MediumItalic.ttf"
        )),
    );
    fonts.font_data.insert(
        "cond_xb".to_string(),
        load_font(include_bytes!(
            "../assets/fonts/BarlowCondensed-ExtraBold.ttf"
        )),
    );

    // Body: Inter
    fonts.font_data.insert(
        "inter".to_string(),
        load_font(include_bytes!("../assets/fonts/Inter-Variable.ttf")),
    );
    fonts.font_data.insert(
        "barlow_med".to_string(),
        load_font(include_bytes!("../assets/fonts/Barlow-Medium.ttf")),
    );
    fonts.font_data.insert(
        "barlow_sb".to_string(),
        load_font(include_bytes!("../assets/fonts/Barlow-SemiBold.ttf")),
    );

    // Monospace: JetBrains Mono
    fonts.font_data.insert(
        "jbmono".to_string(),
        load_font(include_bytes!("../assets/fonts/JetBrainsMono-Variable.ttf")),
    );

    let proportional = fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default();
    proportional.insert(0, "inter".to_string());
    proportional.insert(1, "barlow_sb".to_string());
    proportional.insert(2, "barlow_med".to_string());

    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.insert(0, "jbmono".to_string());

    let display = fonts.families.entry(display_family()).or_default();
    display.insert(0, "cond_xbi".to_string());
    display.insert(1, "cond_bi".to_string());
    display.insert(2, "cond_sbi".to_string());
    display.insert(3, "cond_xb".to_string());

    let nav = fonts.families.entry(nav_family()).or_default();
    nav.insert(0, "cond_sbi".to_string());
    nav.insert(1, "cond_xbi".to_string());
    nav.insert(2, "cond_mi".to_string());

    ctx.set_fonts(fonts);
}
