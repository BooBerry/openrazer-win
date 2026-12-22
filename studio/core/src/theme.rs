//! Colours, type, spacing and the look of egui's own widgets.
//!
//! Surfaces in three steps (window, panel, raised), hairline borders that
//! stand out one step more on hover, inputs sunk below the panel they sit on,
//! and one green accent kept for what is on, selected or primary.  Nothing
//! changes size between states: hover and selection only change colour.
//!
//! In a dark (charcoal) or a light theme, each with or without Windows 11's
//! Mica behind the page: see [`set`].  The colours are read through
//! functions, [`text`] and the like, so a switch shows on the next frame.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle};
use std::sync::Arc;

/// Every colour of the interface, in one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// The window behind the pages: see-through with Mica.
    pub bg: Color32,
    /// The same, never see-through: for what is drawn on its own, such as a
    /// popup window.
    pub base: Color32,
    /// The navigation column, a step away from the page.
    pub nav: Color32,
    /// A panel holding one group of settings.
    pub surface: Color32,
    /// Rows, tiles and secondary buttons inside a panel.
    pub surface_hi: Color32,
    pub surface_hover: Color32,
    /// Something selected: a green wash.
    pub surface_active: Color32,
    /// Inputs and the device canvas: sunk below the panel.
    pub well: Color32,
    /// Panel edges and dividers.
    pub border: Color32,
    /// The edge of anything to type in or click.
    pub border_hi: Color32,
    pub border_hover: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    /// What is on, selected or primary.  On a light page the green is
    /// darker: Razer's own green on white is too faint to read as text.
    pub accent: Color32,
    pub accent_hi: Color32,
    pub accent_dim: Color32,
    /// Text on a fill of the accent.
    pub on_accent: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub info: Color32,
    /// Selected text.
    pub selection: Color32,
    /// Under popups and dialogs.
    pub shadow: Color32,
}

/// Charcoal: the theme Studio has always had.
pub const DARK: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(0x13, 0x14, 0x16),
    base: Color32::from_rgb(0x13, 0x14, 0x16),
    nav: Color32::from_rgb(0x0C, 0x0D, 0x0E),
    surface: Color32::from_rgb(0x1B, 0x1D, 0x20),
    surface_hi: Color32::from_rgb(0x23, 0x26, 0x2A),
    surface_hover: Color32::from_rgb(0x2B, 0x2F, 0x34),
    surface_active: Color32::from_rgb(0x1A, 0x2B, 0x17),
    well: Color32::from_rgb(0x0F, 0x10, 0x12),
    border: Color32::from_rgb(0x2A, 0x2D, 0x32),
    border_hi: Color32::from_rgb(0x3B, 0x40, 0x47),
    border_hover: Color32::from_rgb(0x5A, 0x61, 0x6A),
    text: Color32::from_rgb(0xEC, 0xED, 0xEF),
    text_dim: Color32::from_rgb(0xA4, 0xA9, 0xB0),
    text_faint: Color32::from_rgb(0x6F, 0x75, 0x7D),
    accent: Color32::from_rgb(0x44, 0xD6, 0x2C),
    accent_hi: Color32::from_rgb(0x5E, 0xE6, 0x46),
    accent_dim: Color32::from_rgb(0x2E, 0x8F, 0x1E),
    on_accent: Color32::from_rgb(0x07, 0x14, 0x05),
    danger: Color32::from_rgb(0xF0, 0x55, 0x62),
    warn: Color32::from_rgb(0xF2, 0xB8, 0x3C),
    info: Color32::from_rgb(0x52, 0xAE, 0xF5),
    selection: Color32::from_rgb(0x2C, 0x5A, 0x22),
    shadow: Color32::from_black_alpha(140),
};

/// Light grey pages and near-white panels, as Windows 11's own apps have
/// them; every text colour at 4.5:1 or more on the panels, and the faint one
/// at 3:1, for hints only.
pub const LIGHT: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(0xF3, 0xF4, 0xF5),
    base: Color32::from_rgb(0xF3, 0xF4, 0xF5),
    nav: Color32::from_rgb(0xE8, 0xE9, 0xEB),
    surface: Color32::from_rgb(0xFC, 0xFC, 0xFD),
    surface_hi: Color32::from_rgb(0xF1, 0xF2, 0xF4),
    surface_hover: Color32::from_rgb(0xE6, 0xE8, 0xEB),
    surface_active: Color32::from_rgb(0xE2, 0xF3, 0xDE),
    well: Color32::from_rgb(0xEC, 0xEE, 0xF0),
    border: Color32::from_rgb(0xE0, 0xE2, 0xE5),
    border_hi: Color32::from_rgb(0xC9, 0xCD, 0xD2),
    border_hover: Color32::from_rgb(0xA3, 0xA9, 0xB1),
    text: Color32::from_rgb(0x1A, 0x1C, 0x1F),
    text_dim: Color32::from_rgb(0x55, 0x5B, 0x63),
    text_faint: Color32::from_rgb(0x82, 0x88, 0x90),
    accent: Color32::from_rgb(0x1A, 0x7A, 0x12),
    accent_hi: Color32::from_rgb(0x21, 0x8C, 0x17),
    accent_dim: Color32::from_rgb(0x9C, 0xD4, 0x90),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    danger: Color32::from_rgb(0xC4, 0x2B, 0x38),
    warn: Color32::from_rgb(0x96, 0x5E, 0x00),
    info: Color32::from_rgb(0x15, 0x6C, 0xC0),
    selection: Color32::from_rgb(0xC6, 0xE9, 0xBE),
    shadow: Color32::from_black_alpha(56),
};

/// `palette` on Mica: the page see-through for Windows's backdrop to show,
/// and the navigation column a faint wash over it.  Panels, rows and fields
/// stay solid, so what is on them reads as it always does.
const fn on_mica(palette: Palette) -> Palette {
    Palette {
        bg: Color32::TRANSPARENT,
        nav: if palette.dark { Color32::from_black_alpha(64) } else { Color32::from_rgba_premultiplied(90, 90, 90, 90) },
        ..palette
    }
}

const PALETTES: [Palette; 4] = [DARK, LIGHT, on_mica(DARK), on_mica(LIGHT)];

/// Which of [`PALETTES`]: bit 0 light, bit 1 Mica.
static CHOSEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Choose the theme everything is drawn in from now on.  Call [`restyle`]
/// after it for egui's own widgets.
pub fn set(light: bool, mica: bool) {
    CHOSEN.store(usize::from(light) | usize::from(mica) << 1, std::sync::atomic::Ordering::Relaxed);
}

/// The theme in use.
pub fn palette() -> &'static Palette {
    &PALETTES[CHOSEN.load(std::sync::atomic::Ordering::Relaxed) & 3]
}

/// Whether the page is see-through for Mica.
pub fn mica() -> bool {
    CHOSEN.load(std::sync::atomic::Ordering::Relaxed) & 2 != 0
}

// One function a colour, for drawing code to read as it did when they were
// constants.
pub fn bg() -> Color32 {
    palette().bg
}
pub fn base() -> Color32 {
    palette().base
}
pub fn nav() -> Color32 {
    palette().nav
}
pub fn surface() -> Color32 {
    palette().surface
}
pub fn surface_hi() -> Color32 {
    palette().surface_hi
}
pub fn surface_hover() -> Color32 {
    palette().surface_hover
}
pub fn surface_active() -> Color32 {
    palette().surface_active
}
pub fn well() -> Color32 {
    palette().well
}
pub fn border() -> Color32 {
    palette().border
}
pub fn border_hi() -> Color32 {
    palette().border_hi
}
pub fn border_hover() -> Color32 {
    palette().border_hover
}
pub fn text() -> Color32 {
    palette().text
}
pub fn text_dim() -> Color32 {
    palette().text_dim
}
pub fn text_faint() -> Color32 {
    palette().text_faint
}
pub fn accent() -> Color32 {
    palette().accent
}
pub fn accent_hi() -> Color32 {
    palette().accent_hi
}
pub fn accent_dim() -> Color32 {
    palette().accent_dim
}
pub fn on_accent() -> Color32 {
    palette().on_accent
}
pub fn danger() -> Color32 {
    palette().danger
}
pub fn warn() -> Color32 {
    palette().warn
}
pub fn info() -> Color32 {
    palette().info
}

// -- shape and spacing --------------------------------------------------------------------
/// Panels and tiles.
pub const RADIUS: u8 = 8;
/// Buttons, fields and rows.
pub const RADIUS_SM: u8 = 5;
/// The grid everything is spaced on: between panels and columns.
pub const GAP: f32 = 16.0;
/// Between controls side by side.
pub const SPACING: f32 = 8.0;
/// Inside a panel.
pub const PAD: i8 = 16;
/// Buttons, fields, selects.
pub const CONTROL_H: f32 = 32.0;
pub const CONTROL_H_SM: f32 = 28.0;
/// Width of the label column of a settings row, at most.
pub const LABEL_W: f32 = 260.0;

/// The soft shadow under popups and dialogs.
pub fn shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, 6], blur: 20, spread: 0, color: palette().shadow }
}

/// A soft round glow: `colour` at the centre, fading out by `radius`.
pub fn glow(painter: &egui::Painter, centre: egui::Pos2, radius: egui::Vec2, colour: Color32) {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(centre, colour);
    let steps = 48;
    for i in 0..=steps {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(centre + egui::vec2(a.cos() * radius.x, a.sin() * radius.y), Color32::TRANSPARENT);
    }
    for i in 1..=steps as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The mark: a green ring around a light core.
pub fn logo(painter: &egui::Painter, centre: egui::Pos2, size: f32) {
    painter.circle_stroke(centre, size * 0.36, Stroke::new(size * 0.11, accent()));
    painter.circle_filled(centre, size * 0.13, Color32::from_rgb(0xC8, 0xFF, 0xB8));
}

/// Chinese needs glyphs neither Segoe UI nor egui's own fonts have, and egui
/// draws a box for every character it cannot find. Microsoft YaHei ships with
/// Windows wherever Chinese is shown at all; DengXian, SimHei and SimSun are
/// the fallbacks, and the last two cover installations that keep only the
/// older fonts.
fn add_cjk(fonts: &mut FontDefinitions, load: &dyn Fn(&str) -> Option<Vec<u8>>) {
    const FILES: &[&str] = &["msyh.ttc", "Deng.ttf", "simhei.ttf", "NotoSansSC-VF.ttf", "simsun.ttc", "msjh.ttc"];
    let Some((file, bytes)) = FILES.iter().find_map(|name| load(name).map(|bytes| (*name, bytes))) else {
        return;
    };
    let key = format!("cjk-{file}");
    fonts.font_data.insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
    for family in [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name("bold".into()),
        FontFamily::Name("heavy".into()),
        FontFamily::Name("light".into()),
    ] {
        if let Some(chain) = fonts.families.get_mut(&family) {
            chain.push(key.clone());
        }
    }
}

/// Segoe UI if Windows has it, with egui's own fonts behind for anything it
/// lacks (Cyrillic included); an icon family from Segoe's symbol fonts.
///
/// In the light theme the text is a step lighter: egui draws a glyph's soft
/// edge darker than its coverage (a gamma of 0.55, which keeps light text on
/// dark from looking thin), and that makes dark text on light heavy and
/// smudged.  Call again after switching themes.
pub fn install_fonts(ctx: &egui::Context) {
    let light_theme = !palette().dark;
    let mut fonts = FontDefinitions::default();
    let fonts_dir = std::env::var_os("WINDIR")
        .map(|w| std::path::PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows\Fonts"));
    let load = |name: &str| std::fs::read(fonts_dir.join(name)).ok();

    let regular = if light_theme { load("segoeuisl.ttf").or_else(|| load("segoeui.ttf")) } else { load("segoeui.ttf") };
    if let Some(regular) = regular {
        fonts.font_data.insert("segoe".into(), Arc::new(FontData::from_owned(regular)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    let proportional = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut add_family = |family: &str, files: &[&str]| {
        let mut chain = Vec::new();
        for file in files {
            if let Some(bytes) = load(file) {
                let key = format!("{family}-{file}");
                fonts.font_data.insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
                chain.push(key);
                break;
            }
        }
        chain.extend(proportional.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), chain);
    };
    add_family("bold", &["seguisb.ttf", "segoeuib.ttf"]);
    // Headings: bold on dark, semibold on light, which looks as heavy there.
    add_family("heavy", if light_theme { &["seguisb.ttf", "segoeuib.ttf"] } else { &["segoeuib.ttf", "seguisb.ttf"] });
    add_family("light", &["segoeuil.ttf", "segoeuisl.ttf"]);
    if let Some(icons) = load("SegoeIcons.ttf").or_else(|| load("segmdl2.ttf")) {
        fonts.font_data.insert("icons".into(), Arc::new(FontData::from_owned(icons)));
        fonts.families.insert(FontFamily::Name("icons".into()), vec!["icons".into()]);
    } else {
        fonts.families.insert(FontFamily::Name("icons".into()), proportional.clone());
    }
    if crate::i18n::current() == crate::i18n::Lang::Zh || crate::i18n::system() == crate::i18n::Lang::Zh {
        add_cjk(&mut fonts, &load);
    }
    ctx.set_fonts(fonts);
}

pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Semibold: titles, labels that matter, numbers.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heavy".into()))
}

pub fn light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("light".into()))
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

/// Glyphs from Segoe Fluent Icons / MDL2 Assets.
pub mod icon {
    pub const HOME: &str = "\u{E80F}";
    pub const DEVICES: &str = "\u{E772}";
    pub const LIGHTING: &str = "\u{E781}";
    pub const MACROS: &str = "\u{E765}";
    pub const INTEGRATIONS: &str = "\u{E71B}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const PLAY: &str = "\u{E768}";
    pub const STOP: &str = "\u{E71A}";
    pub const DELETE: &str = "\u{E74D}";
    pub const EDIT: &str = "\u{E70F}";
    pub const ADD: &str = "\u{E710}";
    pub const POWER: &str = "\u{E7E8}";
    pub const BRIGHTNESS: &str = "\u{E706}";
    pub const INFO: &str = "\u{E946}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const CHECK: &str = "\u{E73E}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const RECORD: &str = "\u{E7C8}";
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
    pub const UP: &str = "\u{E74A}";
    pub const DOWN: &str = "\u{E74B}";
    pub const EYE: &str = "\u{E7B3}";
    pub const EYE_OFF: &str = "\u{ED1A}";
    pub const LAYERS: &str = "\u{E81E}";
    pub const SELECT_ALL: &str = "\u{E8B3}";
    pub const CLEAR: &str = "\u{E894}";
    pub const SYNC: &str = "\u{E895}";
    pub const KEYBOARD: &str = "\u{E765}";
    pub const MOUSE: &str = "\u{E962}";
    pub const HEADSET: &str = "\u{E7F6}";
    pub const GAME: &str = "\u{E7FC}";
    pub const BATTERY: &str = "\u{E83F}";
    pub const SPEED: &str = "\u{EC4A}";
    pub const DOWNLOAD: &str = "\u{E896}";
    pub const SAVE: &str = "\u{E74E}";
    pub const COPY: &str = "\u{E8C8}";
    pub const LINK: &str = "\u{E71B}";
    pub const APP: &str = "\u{ECAA}";
    pub const BULB: &str = "\u{EA80}";
    pub const CODE: &str = "\u{E943}";
    pub const HEART: &str = "\u{EB51}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const WRENCH: &str = "\u{E90F}";
    pub const CLOSE: &str = "\u{E711}";
    pub const SWITCH: &str = "\u{E8AB}";
    pub const PROFILE: &str = "\u{E77B}";
    pub const TEXT: &str = "\u{E8D2}";
    pub const TIMER: &str = "\u{E916}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const CHAT: &str = "\u{E8BD}";
    pub const MUSIC: &str = "\u{E8D6}";
    pub const SCREEN: &str = "\u{E7F4}";
    pub const BELL: &str = "\u{EA8F}";
    pub const PALETTE: &str = "\u{E790}";
    pub const GLOBE: &str = "\u{E774}";
    pub const HOMEAUTO: &str = "\u{E80F}";
    pub const STAR: &str = "\u{E734}";
    pub const STAR_FILLED: &str = "\u{E735}";
    pub const TOOLS: &str = "\u{EC7A}";
}

/// The fonts and the look of every widget, in the theme chosen with [`set`].
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    restyle(ctx);
}

/// egui's own widgets in the theme chosen with [`set`]: called again after a
/// switch.  egui is told which theme it is in, rather than left to follow
/// Windows's, which would bring in its own light look.
pub fn restyle(ctx: &egui::Context) {
    let p = palette();
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Heading, bold(22.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.slider_width = 220.0;
    style.spacing.interact_size = egui::vec2(32.0, CONTROL_H);
    style.spacing.combo_width = 200.0;
    style.spacing.combo_height = 320.0;
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.window_margin = Margin::same(PAD);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.icon_width = 16.0;
    style.spacing.icon_width_inner = 8.0;
    style.interaction.selectable_labels = false;

    let mut visuals = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    // Panels with no fill of their own, such as a popup window's, are never
    // see-through: only the main window's page is, which fills itself.
    visuals.panel_fill = p.base;
    visuals.window_fill = p.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_hi);
    visuals.window_corner_radius = CornerRadius::same(RADIUS);
    visuals.window_shadow = shadow();
    visuals.popup_shadow = shadow();
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_SM + 1);
    visuals.extreme_bg_color = p.well;
    visuals.faint_bg_color = p.surface;
    visuals.code_bg_color = p.well;
    visuals.selection.bg_fill = p.selection;
    // The focus ring of anything typed into.
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;
    visuals.override_text_color = None;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;
    visuals.striped = false;
    let widgets = &mut visuals.widgets;
    for w in [&mut widgets.noninteractive, &mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
        w.corner_radius = CornerRadius::same(RADIUS_SM);
        // Never grow on hover: a growing widget nudges its neighbours.
        w.expansion = 0.0;
    }
    widgets.noninteractive.bg_fill = p.surface;
    widgets.noninteractive.weak_bg_fill = p.surface;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    widgets.inactive.bg_fill = p.surface_hi;
    widgets.inactive.weak_bg_fill = p.surface_hi;
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_hi);
    widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    widgets.hovered.bg_fill = p.surface_hover;
    widgets.hovered.weak_bg_fill = p.surface_hover;
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_hover);
    widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    widgets.active.bg_fill = p.surface_hover;
    widgets.active.weak_bg_fill = p.surface_hover;
    widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    widgets.open.bg_fill = p.surface_hover;
    widgets.open.weak_bg_fill = p.surface_hover;
    widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    style.visuals = visuals;
    let theme = if p.dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(theme);
    ctx.set_style_of(theme, style);
}
