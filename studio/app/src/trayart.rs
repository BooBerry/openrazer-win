//! The tray's battery icons (issue #45), drawn pixel by pixel at the tray's
//! own size: at 16 to 32 pixels, a bigger picture scaled down blurs digits
//! and lines.  Six styles to choose from, each in the taskbar's own ink so
//! it fits a light or a dark taskbar; see `taskbar.rs`.

use crate::taskbar::Look;
use serde::{Deserialize, Serialize};

/// What a battery icon says with its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charge {
    Normal,
    /// At or under the charge the low-battery warning comes at.
    Low,
    Charging,
    /// The last level it reported, from a device not here now.
    Offline,
}

/// How a battery icon looks: chosen in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// A battery with the number inside it.
    #[default]
    Battery,
    /// The number alone, like the clock beside it.
    Digits,
    /// A battery filled to the level, as Windows draws a laptop's.
    Gauge,
    /// The number in a ring that fills with the level.
    Ring,
    /// What the device is, with a level bar under it.
    Device,
    /// The number on a rounded tile.
    Tile,
    /// A bold number on a dark plate, coloured from red to green by the
    /// level, as razer-taskbar draws it: readable on any taskbar.
    Plate,
    /// razer-taskbar's numeric icon whole: the plate as a battery, its
    /// outline and terminal in the number's colour, and a yellow bolt
    /// across its corner while charging.
    BatteryPlate,
    /// The number over a bar along the bottom filled to the level.
    Bar,
    /// A battery standing up, filled from the bottom.
    Upright,
    /// A battery standing up with four bars in it, one lit for each full
    /// fifth of the charge, as razer-taskbar draws it.
    Cells,
    /// Four bars rising like a signal meter, lit to the level.
    Segments,
    /// A circle filled like a pie to the level.
    Pie,
}

impl Style {
    pub const ALL: [Style; 13] = [
        Style::Battery,
        Style::Digits,
        Style::Bar,
        Style::Plate,
        Style::BatteryPlate,
        Style::Tile,
        Style::Ring,
        Style::Gauge,
        Style::Upright,
        Style::Cells,
        Style::Segments,
        Style::Pie,
        Style::Device,
    ];

    /// Whether the icon has a number in it, which the number size changes.
    pub fn has_number(self) -> bool {
        !matches!(self, Style::Gauge | Style::Device | Style::Upright | Style::Cells | Style::Segments | Style::Pie)
    }
}

/// What the plate styles draw their number on: chosen in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    /// razer-taskbar's own: bright colours on near-black.
    #[default]
    Dark,
    /// Darker colours on near-white.
    Light,
    /// No plate: the taskbar, Mica's tint and all, shows through, and the
    /// colours follow its light or dark theme.
    Clear,
}

/// How the battery plate shows that it is charging: chosen in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeMark {
    /// razer-taskbar's own: a yellow bolt across the lower right, over the
    /// number's second digit.
    #[default]
    Bolt,
    /// The outline and terminal turn yellow, and the number is left whole.
    Outline,
}

/// The font of an icon's number, as chosen in Settings: a few presets, or
/// any font installed on the computer.  Apart from the pixel digits these
/// are read from Windows's Fonts folders when first used; none is shipped
/// with Studio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Font {
    /// Studio's own block digits: every edge on a pixel, the sharpest.
    #[default]
    Pixel,
    /// Arial Bold, which razer-taskbar sets its numbers in.
    Arial,
    /// Windows's own.
    SegoeUi,
    /// Narrow and heavy: the tallest digits in the width of an icon.
    Impact,
    /// The font file chosen in Settings.
    Custom,
}

impl Font {
    pub const ALL: [Font; 5] = [Font::Pixel, Font::Arial, Font::SegoeUi, Font::Impact, Font::Custom];

    /// A preset's file, Windows's first; on other systems a font drawn to
    /// the same measurements, for working on Studio there.
    fn files(self) -> &'static [&'static str] {
        match self {
            Font::Pixel | Font::Custom => &[],
            Font::Arial => &["arialbd.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"],
            Font::SegoeUi => &["segoeuib.ttf", "/usr/share/fonts/truetype/crosextra/Carlito-Bold.ttf"],
            Font::Impact => &["impact.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf"],
        }
    }

    /// Where a preset's font is on this computer, if it is.  A bare file
    /// name is in Windows's Fonts folder.
    fn path(self) -> Option<std::path::PathBuf> {
        let windows = std::env::var_os("WINDIR").map(|w| std::path::Path::new(&w).join("Fonts"));
        self.files().iter().find_map(|file| {
            let path = if file.starts_with('/') { std::path::PathBuf::from(file) } else { windows.as_ref()?.join(file) };
            path.is_file().then_some(path)
        })
    }

    /// Whether a preset can be drawn here: the pixel digits always can.
    pub fn installed(self) -> bool {
        match self {
            Font::Pixel | Font::Custom => true,
            _ => self.path().is_some(),
        }
    }

    /// What the icons draw with: for [`Font::Custom`], the file `custom`.
    pub fn typeface(self, custom: Option<&str>) -> Typeface {
        let path = match self {
            Font::Pixel => None,
            Font::Custom => custom.map(std::path::PathBuf::from),
            preset => preset.path(),
        };
        path.map_or(Typeface::PIXEL, Typeface::of)
    }
}

/// The font an icon is drawn with: the pixel digits, or a font file known
/// by a number, so that a look stays a small value that can be compared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Typeface(Option<u64>);

fn font_files() -> std::sync::MutexGuard<'static, std::collections::HashMap<u64, std::path::PathBuf>> {
    use std::sync::{Mutex, OnceLock};
    static FILES: OnceLock<Mutex<std::collections::HashMap<u64, std::path::PathBuf>>> = OnceLock::new();
    FILES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

impl Typeface {
    pub const PIXEL: Typeface = Typeface(None);

    fn of(path: std::path::PathBuf) -> Typeface {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut hasher);
        let id = hasher.finish();
        font_files().insert(id, path);
        Typeface(Some(id))
    }

    fn path(self) -> Option<std::path::PathBuf> {
        font_files().get(&self.0?).cloned()
    }
}

/// A font installed on this computer, for the custom font list.
#[derive(Clone, Debug)]
pub struct Installed {
    /// Its full name, as in Windows's Fonts settings: "Arial Bold".
    pub name: String,
    pub path: String,
}

/// Every font installed for everyone and for this user, by name; looked
/// for once.  Only the start of each file is read, for its name.
pub fn installed_fonts() -> &'static [Installed] {
    use std::sync::OnceLock;
    static FONTS: OnceLock<Vec<Installed>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut folders: Vec<std::path::PathBuf> = Vec::new();
        if let Some(windows) = std::env::var_os("WINDIR") {
            folders.push(std::path::Path::new(&windows).join("Fonts"));
        }
        // Fonts installed by a user without administrator rights.
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            folders.push(std::path::Path::new(&local).join("Microsoft").join("Windows").join("Fonts"));
        }
        if std::env::var_os("WINDIR").is_none() {
            folders.push("/usr/share/fonts".into());
        }
        let mut fonts = Vec::new();
        let mut pending = folders;
        while let Some(folder) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                let extension = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
                if !matches!(extension.as_deref(), Some("ttf" | "otf" | "ttc")) {
                    continue;
                }
                if let Some(name) = font_name(&path) {
                    fonts.push(Installed { name, path: path.to_string_lossy().into_owned() });
                }
            }
        }
        fonts.sort_by_key(|f| f.name.to_lowercase());
        fonts.dedup_by(|a, b| a.name == b.name);
        fonts
    })
}

/// The full name in a font file's name table (the first font of a
/// collection): English for Windows if it has it, else any Unicode one.
fn font_name(path: &std::path::Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let mut read_at = |offset: u64, len: usize| -> Option<Vec<u8>> {
        let mut bytes = vec![0; len];
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    };
    let u16_at = |b: &[u8], i: usize| -> Option<usize> { Some(usize::from(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))) };
    let u32_at = |b: &[u8], i: usize| -> Option<u64> { Some(u64::from(u32::from_be_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]))) };
    let mut start = 0;
    let head = read_at(0, 12)?;
    if &head[0..4] == b"ttcf" {
        start = u32_at(&read_at(12, 4)?, 0)?;
    }
    let tables = u16_at(&read_at(start + 4, 2)?, 0)?;
    let directory = read_at(start + 12, tables * 16)?;
    let entry = (0..tables).map(|i| i * 16).find(|&i| &directory[i..i + 4] == b"name")?;
    let (offset, length) = (u32_at(&directory, entry + 8)?, u32_at(&directory, entry + 12)? as usize);
    let table = read_at(offset, length.min(1 << 20))?;
    let (count, strings) = (u16_at(&table, 2)?, u16_at(&table, 4)?);
    let mut best: Option<(u8, String)> = None;
    for i in 0..count {
        let r = 6 + i * 12;
        let (platform, encoding, language, name_id) = (u16_at(&table, r)?, u16_at(&table, r + 2)?, u16_at(&table, r + 4)?, u16_at(&table, r + 6)?);
        if name_id != 4 || !(platform == 0 || (platform == 3 && matches!(encoding, 1 | 10))) {
            continue;
        }
        let (len, at) = (u16_at(&table, r + 8)?, strings + u16_at(&table, r + 10)?);
        let raw = table.get(at..at + len)?;
        let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        let rank = if platform == 3 && language == 0x409 { 0 } else { 1 };
        if best.as_ref().is_none_or(|(b, _)| rank < *b) {
            best = Some((rank, String::from_utf16_lossy(&units)));
        }
    }
    best.map(|(_, name)| name).filter(|n| !n.trim().is_empty())
}

/// A number set in a font: how much of each pixel its ink covers, cropped
/// to the ink, at a size far above an icon's so that shrinking it smooths
/// its edges.
struct Set {
    w: usize,
    h: usize,
    cover: Vec<f32>,
}

/// The size numbers are set at before they are shrunk to an icon.
const SET_SIZE: f32 = 96.0;

/// `text` set in `typeface`, kept: icons are drawn again every time a level
/// changes, and the numbers are few.  None if the font cannot be read.
fn set_in(typeface: Typeface, text: &str) -> Option<std::sync::Arc<Set>> {
    typeface.0?;
    use egui::epaint::text::{FontData, FontDefinitions, FontFamily, Fonts, TextOptions};
    use egui::epaint::FontColorTransferFunction;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    type Cache = (HashMap<Typeface, Option<Fonts>>, HashMap<(Typeface, String), Option<Arc<Set>>>);
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let (fonts, sets) = &mut *cache;
    if let Some(set) = sets.get(&(typeface, text.to_string())) {
        return set.clone();
    }
    let fonts = fonts.entry(typeface).or_insert_with(|| {
            // A file that is no font is left to the pixel digits.
            let bytes = std::fs::read(typeface.path()?).ok()?;
            font_ok(&bytes)?;
            let mut definitions = FontDefinitions::empty();
            definitions.font_data.insert("face".into(), Arc::new(FontData::from_owned(bytes)));
            definitions.families.insert(FontFamily::Proportional, vec!["face".into()]);
            // The glyphs' plain coverage, which the icon is drawn from: no
            // ramp for dark or light text, no snapping to pixels at a size
            // the glyph is never shown at, one copy of each glyph.
            let options = TextOptions {
                color_transfer_function: FontColorTransferFunction::Off,
                font_hinting: false,
                subpixel_binning: false,
                ..TextOptions::default()
            };
            Some(Fonts::new(options, definitions))
        });
    let set = fonts.as_mut().and_then(|fonts| {
        let galley = fonts.with_pixels_per_point(1.0).layout_no_wrap(text.to_string(), egui::FontId::proportional(SET_SIZE), egui::Color32::WHITE);
        let atlas = fonts.image();
        let [atlas_w, _] = atlas.resolution();
        let atlas = atlas.pixels();
        // Each glyph's ink, where it sits: then cropped to all of them.
        let glyphs: Vec<_> = galley
            .rows
            .iter()
            .flat_map(|placed| {
                placed.row.glyphs.iter().map(move |g| {
                    let mut g = *g;
                    g.pos += placed.pos.to_vec2();
                    g
                })
            })
            .filter(|g| !g.uv_rect.is_nothing())
            .collect();
        let left = glyphs.iter().map(|g| g.pos.x + g.uv_rect.offset.x).fold(f32::MAX, f32::min);
        let top = glyphs.iter().map(|g| g.pos.y + g.uv_rect.offset.y).fold(f32::MAX, f32::min);
        let right = glyphs.iter().map(|g| g.pos.x + g.uv_rect.offset.x + g.uv_rect.size.x).fold(f32::MIN, f32::max);
        let bottom = glyphs.iter().map(|g| g.pos.y + g.uv_rect.offset.y + g.uv_rect.size.y).fold(f32::MIN, f32::max);
        if glyphs.is_empty() || right <= left || bottom <= top {
            return None;
        }
        let (w, h) = ((right - left).ceil() as usize + 1, (bottom - top).ceil() as usize + 1);
        let mut cover = vec![0.0f32; w * h];
        for g in glyphs {
            let (x0, y0) = ((g.pos.x + g.uv_rect.offset.x - left).round() as usize, (g.pos.y + g.uv_rect.offset.y - top).round() as usize);
            let [u0, v0] = g.uv_rect.min.map(usize::from);
            let [u1, v1] = g.uv_rect.max.map(usize::from);
            for v in v0..v1 {
                for u in u0..u1 {
                    let (x, y) = (x0 + u - u0, y0 + v - v0);
                    if x < w && y < h {
                        let c = &mut cover[y * w + x];
                        *c = c.max(f32::from(atlas[v * atlas_w + u].a()) / 255.0);
                    }
                }
            }
        }
        Some(Arc::new(Set { w, h, cover }))
    });
    sets.insert((typeface, text.to_string()), set.clone());
    set
}

/// Whether `bytes` look like a font egui can read: a font file's tag, and
/// the tables it cannot do without.  egui stops the program on a font it
/// cannot read, and Studio is built to abort on that, not to recover.
fn font_ok(bytes: &[u8]) -> Option<()> {
    let u16_at = |i: usize| -> Option<usize> { Some(usize::from(u16::from_be_bytes([*bytes.get(i)?, *bytes.get(i + 1)?]))) };
    let u32_at = |i: usize| -> Option<usize> { Some(u32::from_be_bytes([*bytes.get(i)?, *bytes.get(i + 1)?, *bytes.get(i + 2)?, *bytes.get(i + 3)?]) as usize) };
    let start = if bytes.get(0..4)? == b"ttcf" { u32_at(12)? } else { 0 };
    let tag = bytes.get(start..start + 4)?;
    if !(tag == [0, 1, 0, 0] || tag == b"OTTO" || tag == b"true") {
        return None;
    }
    let tables = u16_at(start + 4)?;
    let has = |name: &[u8]| {
        (0..tables).any(|i| {
            let entry = start + 12 + i * 16;
            bytes.get(entry..entry + 4) == Some(name) && u32_at(entry + 8).zip(u32_at(entry + 12)).is_some_and(|(at, len)| at.checked_add(len).is_some_and(|end| end <= bytes.len()))
        })
    };
    (has(b"head") && has(b"hhea") && has(b"maxp") && has(b"cmap") && (has(b"glyf") || has(b"CFF ") || has(b"CFF2"))).then_some(())
}

/// `text` in the canvas's typeface, as big as fits in the box and centred;
/// with `large`, stretched up to half as tall again where the box has room
/// above and below.  False if the font is not there.
fn set_number(canvas: &mut Canvas, text: &str, (x, y, w, h): (usize, usize, usize, usize), large: bool, colour: [u8; 4]) -> bool {
    let Some(set) = set_in(canvas.typeface, text) else { return false };
    let scale = (w as f32 / set.w as f32).min(h as f32 / set.h as f32);
    let tw = ((set.w as f32 * scale).round() as usize).clamp(1, w);
    let mut th = ((set.h as f32 * scale).round() as usize).clamp(1, h);
    if large {
        th = ((th as f32 * 1.5).round() as usize).min(h);
    }
    let (left, top) = (x + (w - tw) / 2, y + (h - th) / 2);
    // Each icon pixel the average of the set's pixels under it.
    let (fx, fy) = (set.w as f32 / tw as f32, set.h as f32 / th as f32);
    for ty in 0..th {
        for tx in 0..tw {
            let (sx0, sx1) = ((tx as f32 * fx) as usize, (((tx + 1) as f32 * fx).ceil() as usize).min(set.w));
            let (sy0, sy1) = ((ty as f32 * fy) as usize, (((ty + 1) as f32 * fy).ceil() as usize).min(set.h));
            let mut sum = 0.0;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    sum += set.cover[sy * set.w + sx];
                }
            }
            let area = ((sx1 - sx0) * (sy1 - sy0)).max(1) as f32;
            // A little more contrast than the plain average: at ten pixels
            // tall, soft edges read as blur.
            let c = ((sum / area - 0.5) * 1.3 + 0.5).clamp(0.0, 1.0);
            if c > 0.0 {
                canvas.blend(left + tx, top + ty, with_alpha(colour, c));
            }
        }
    }
    true
}

/// What a full battery shows in place of "100", which at 16 pixels is three
/// digits squeezed into the width of two: chosen in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Full {
    #[default]
    Number,
    Tick,
    /// A full battery.
    Battery,
}

/// What kind of device the icon stands for, for [`Style::Device`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Keyboard,
    Headset,
    #[default]
    Other,
}

impl Kind {
    /// From the daemon's device type.
    pub fn from_type(kind: &str) -> Kind {
        match kind {
            "mouse" => Kind::Mouse,
            "keyboard" | "keypad" => Kind::Keyboard,
            "headset" => Kind::Headset,
            _ => Kind::Other,
        }
    }
}

/// Everything one icon shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    /// 0 to 100.
    pub level: u8,
    pub charge: Charge,
    pub style: Style,
    /// The number takes as much of the icon as it can: the tray's icons are
    /// 16 pixels at 100% scaling, whatever the screen, and Windows decides that.
    pub large: bool,
    pub kind: Kind,
    /// Colour a device that is fine from red to green by its charge, instead
    /// of in the taskbar's ink.
    pub by_level: bool,
    /// What it shows at 100%.
    pub full: Full,
    /// What the plate styles are drawn on.
    pub backdrop: Backdrop,
    /// How the battery plate shows it is charging.
    pub charge_mark: ChargeMark,
    /// What the number is set in.
    pub typeface: Typeface,
}

/// The colours of an icon on one taskbar, RGBA.
struct Ink {
    /// The outline and the number: the taskbar's own text colour.
    ink: [u8; 4],
    /// The same, faded: a device that is not here now.
    faint: [u8; 4],
    low: [u8; 4],
    charging: [u8; 4],
    /// What goes on a solid red or green tile.
    on_low: [u8; 4],
    on_charging: [u8; 4],
    /// Red to green by fifths of the charge, when chosen in Settings.
    levels: Option<[[u8; 4]; 5]>,
    /// The fills are made stronger: the taskbar is close to one of the state
    /// colours, and a faint tint of it would not show.
    strong: bool,
}

impl Ink {
    fn for_look(look: &Look, by_level: bool) -> Ink {
        if !look.dark {
            // A shade darker on light, to stay as readable as on dark: the
            // yellow especially, which on a light taskbar is all but white.
            return Ink {
                levels: by_level.then_some(LIGHT_LEVELS),
                ink: [26, 26, 26, 255],
                faint: [0, 0, 0, 92],
                low: [205, 38, 44, 255],
                charging: [24, 135, 12, 255],
                on_low: [255, 255, 255, 255],
                on_charging: [255, 255, 255, 255],
                strong: false,
            };
        }
        let mut ink = Ink {
            ink: [255, 255, 255, 255],
            faint: [255, 255, 255, 97],
            low: [255, 90, 95, 255],
            charging: [70, 214, 44, 255],
            on_low: [255, 255, 255, 255],
            on_charging: [15, 20, 16, 255],
            levels: by_level.then_some(PLATE_LEVELS),
            strong: false,
        };
        // A taskbar painted red or green would swallow the colour that matches
        // it: that one goes lighter, and the fills stronger.
        match look.accent.map(hue) {
            Some(Some(h)) if !(30.0..330.0).contains(&h) => {
                (ink.low, ink.on_low, ink.strong) = ([255, 170, 172, 255], [60, 10, 12, 255], true);
            }
            Some(Some(h)) if (75.0..165.0).contains(&h) => (ink.charging, ink.strong) = ([160, 255, 140, 255], true),
            _ => {}
        }
        ink
    }

    /// The colour of the state itself: the ink when all is well, or the
    /// colour of its charge.
    fn tone(&self, face: &Face) -> [u8; 4] {
        match face.charge {
            Charge::Normal => self.levels.map_or(self.ink, |levels| levels[band(face.level)]),
            Charge::Low => self.low,
            Charge::Charging => self.charging,
            Charge::Offline => self.faint,
        }
    }
}

/// Which fifth of the charge `level` is in, 0 to 4.
fn band(level: u8) -> usize {
    usize::from(level.min(99) / 20)
}

/// Red, orange, yellow, lime, green: bright, for a dark background.
/// The green is razer-taskbar's, #44D62C.
const PLATE_LEVELS: [[u8; 4]; 5] = [[255, 77, 77, 255], [255, 150, 50, 255], [255, 214, 10, 255], [180, 225, 40, 255], [68, 214, 44, 255]];

/// The same, darker, for a light background: the yellow especially, which
/// on near-white is all but invisible.
const LIGHT_LEVELS: [[u8; 4]; 5] = [[205, 38, 44, 255], [196, 90, 0, 255], [150, 110, 0, 255], [86, 130, 0, 255], [24, 135, 12, 255]];

/// What the icon says: its level, or a symbol for a full battery.
fn label(face: &Face) -> String {
    match (face.level, face.full) {
        (100, Full::Tick) => TICK.to_string(),
        (100, Full::Battery) => FULL.to_string(),
        _ => face.level.to_string(),
    }
}

/// Stand-ins for the symbols in the text of a number.
const TICK: &str = "v";
const FULL: &str = "f";

/// Distance from (x, y) to the segment from `a` to `b`.
fn to_segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

/// The hue of `rgb` in degrees, or none for a grey.
fn hue(rgb: [u8; 3]) -> Option<f32> {
    let [r, g, b] = rgb.map(|c| f32::from(c) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max - min < 0.12 {
        return None;
    }
    let d = max - min;
    let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    Some(h * 60.0)
}

fn with_alpha(colour: [u8; 4], alpha: f32) -> [u8; 4] {
    [colour[0], colour[1], colour[2], (f32::from(colour[3]) * alpha.clamp(0.0, 1.0)).round() as u8]
}

/// The digits 0 to 9, three pixels wide and five high, a row a number.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// A lightning bolt, five pixels wide and eight high.
const BOLT: [u8; 8] = [0b00110, 0b01100, 0b11000, 0b11111, 0b00110, 0b01100, 0b11000, 0b10000];

/// An icon being drawn: straight (not premultiplied) RGBA.
struct Canvas {
    size: usize,
    pixels: Vec<u8>,
    typeface: Typeface,
}

impl Canvas {
    fn new(size: usize) -> Canvas {
        Canvas { size, pixels: vec![0; size * size * 4], typeface: Typeface::PIXEL }
    }

    fn put(&mut self, x: usize, y: usize, colour: [u8; 4]) {
        if x < self.size && y < self.size {
            let i = (y * self.size + x) * 4;
            self.pixels[i..i + 4].copy_from_slice(&colour);
        }
    }

    /// `colour` over what is there, by its alpha.
    fn blend(&mut self, x: usize, y: usize, colour: [u8; 4]) {
        if x >= self.size || y >= self.size || colour[3] == 0 {
            return;
        }
        let i = (y * self.size + x) * 4;
        let (a, b) = (f32::from(colour[3]) / 255.0, f32::from(self.pixels[i + 3]) / 255.0);
        let out = a + b * (1.0 - a);
        for (k, &value) in colour.iter().take(3).enumerate() {
            let mixed = (f32::from(value) * a + f32::from(self.pixels[i + k]) * b * (1.0 - a)) / out.max(f32::EPSILON);
            self.pixels[i + k] = mixed.round() as u8;
        }
        self.pixels[i + 3] = (out * 255.0).round() as u8;
    }

    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, colour: [u8; 4]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, colour);
            }
        }
    }

    /// Paint where `coverage` (0 to 1, at a point in pixels) is above 0,
    /// sampled four by four in each pixel, so curves are smooth.
    fn shape(&mut self, colour: [u8; 4], coverage: impl Fn(f32, f32) -> bool) {
        for y in 0..self.size {
            for x in 0..self.size {
                let mut hits = 0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        if coverage(x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0) {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    self.blend(x, y, with_alpha(colour, hits as f32 / 16.0));
                }
            }
        }
    }

    /// `text` in block digits, each pixel of a digit `sx` wide and `sy` high.
    fn number(&mut self, text: &str, left: usize, top: usize, (sx, sy): (usize, usize), gap: usize, colour: [u8; 4]) {
        let mut x0 = left;
        for digit in text.bytes().map(|b| usize::from(b - b'0')) {
            if digit == 1 && narrow_one(text) {
                self.rect(x0, top, sx, 5 * sy, colour);
                x0 += sx + gap;
                continue;
            }
            let mid = middle(sx);
            if digit == 1 {
                // Its stem is the middle column, which is narrow: drawn as a
                // stroke as thick as the others, a flag on its left at the
                // top and no foot, the way most typefaces draw a 1.
                let stem = x0 + (2 * sx + mid - sx).div_ceil(2);
                self.rect(stem, top, sx, 5 * sy, colour);
                self.rect(stem.saturating_sub(sx), top + sy, sx, sy, colour);
                x0 += 2 * sx + mid + gap;
                continue;
            }
            let (lefts, widths) = ([0, sx, sx + mid], [sx, mid, sx]);
            for (row, bits) in DIGITS[digit].iter().enumerate() {
                for column in 0..3 {
                    if bits & (0b100 >> column) != 0 {
                        self.rect(x0 + lefts[column], top + row * sy, widths[column], sy, colour);
                    }
                }
            }
            x0 += 2 * sx + mid + gap;
        }
    }

    /// The bolt, each of its pixels `scale` a side, from (`left`, `top`).
    fn bolt(&mut self, left: usize, top: usize, scale: usize, colour: [u8; 4]) {
        for (row, bits) in BOLT.iter().enumerate() {
            for column in 0..5 {
                if bits & (0b10000 >> column) != 0 {
                    self.rect(left + column * scale, top + row * scale, scale, scale, colour);
                }
            }
        }
    }
}

/// "100" draws its 1 as a single bar: three full digits are a pixel too
/// wide for the inside of a 16-pixel battery.
fn narrow_one(text: &str) -> bool {
    text.len() == 3
}

/// How wide `text` is in digits `sx` wide with `gap` between them.
fn text_width(text: &str, sx: usize, gap: usize) -> usize {
    let digits: usize = text.bytes().map(|b| if b == b'1' && narrow_one(text) { sx } else { 2 * sx + middle(sx) }).sum();
    digits + (text.len() - 1) * gap
}

/// A digit's middle column, narrower than its strokes: it only holds the
/// insides of 0, 8 and the like, and the pixel it saves is the margin a
/// 16-pixel icon has no other room for.  Strokes stay two pixels thick.
fn middle(sx: usize) -> usize {
    sx.div_ceil(2)
}

/// The biggest digit pixels for `text` in a `w` by `h` box: the same both
/// ways, or with `large` up to twice as tall as wide, for a number that fills
/// a small icon.  With the gap between digits, and none if it does not fit.
fn digit_scale(text: &str, w: usize, h: usize, large: bool) -> Option<((usize, usize), usize)> {
    let mut best: Option<((usize, usize), usize)> = None;
    for sx in 1usize..=8 {
        // Large digits sit closer together: there is little room across.
        let gap = if large { sx.div_ceil(2) } else { sx };
        if text_width(text, sx, gap) > w {
            break;
        }
        let tallest = if large { 2 * sx } else { sx };
        for sy in (sx..=tallest).rev() {
            if 5 * sy <= h {
                if best.is_none_or(|((bx, by), _)| sx * sy > bx * by) {
                    best = Some(((sx, sy), gap));
                }
                break;
            }
        }
    }
    best
}

/// The number centred in the box, as big as fits; false if it does not.
fn centred_number(canvas: &mut Canvas, text: &str, (x, y, w, h): (usize, usize, usize, usize), large: bool, colour: [u8; 4]) -> bool {
    if text == TICK {
        tick(canvas, (x, y, w, h), colour);
        return true;
    }
    if text == FULL {
        full_battery(canvas, (x, y, w, h), colour);
        return true;
    }
    if canvas.typeface != Typeface::PIXEL && set_number(canvas, text, (x, y, w, h), large, colour) {
        return true;
    }
    let Some(((sx, sy), gap)) = digit_scale(text, w, h, large) else { return false };
    let width = text_width(text, sx, gap);
    canvas.number(text, x + (w - width) / 2, y + (h - 5 * sy) / 2, (sx, sy), gap, colour);
    true
}

/// A tick as big as fits in the box, its stroke a fifth of it.
fn tick(canvas: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize), colour: [u8; 4]) {
    let d = w.min(h) as f32;
    let (left, top) = (x as f32 + (w as f32 - d) / 2.0, y as f32 + (h as f32 - d) / 2.0);
    let at = |u: f32, v: f32| (left + u * d, top + v * d);
    let (a, b, c) = (at(0.1, 0.52), at(0.38, 0.8), at(0.9, 0.2));
    let half = (d / 5.0).max(1.5) / 2.0 + 0.25;
    canvas.shape(colour, |px, py| to_segment(px, py, a, b) <= half || to_segment(px, py, b, c) <= half);
}

/// A full battery as wide as the box, half as tall as wide: an outline, a
/// pixel's gap, and solid inside; just solid where there is no room.
fn full_battery(canvas: &mut Canvas, (x, y, w, h): (usize, usize, usize, usize), colour: [u8; 4]) {
    let tip_w = (w / 10).max(1);
    let body_w = w - tip_w;
    let body_h = (w * 6 / 10).min(h).max(3);
    let top = y + (h - body_h) / 2;
    let line = (w / 14).max(1);
    let tip_h = (body_h / 2).max(1);
    canvas.rect(x + body_w, top + (body_h - tip_h) / 2, tip_w, tip_h, colour);
    if body_w < 9 || body_h < 6 {
        canvas.rect(x, top, body_w, body_h, colour);
        return;
    }
    canvas.rect(x, top, body_w, line, colour);
    canvas.rect(x, top + body_h - line, body_w, line, colour);
    canvas.rect(x, top, line, body_h, colour);
    canvas.rect(x + body_w - line, top, line, body_h, colour);
    let inset = 2 * line;
    canvas.rect(x + inset, top + inset, body_w - 2 * inset, body_h - 2 * inset, colour);
}

/// A battery icon, `look.size` pixels a side, RGBA.
pub fn battery_rgba(face: &Face, look: &Look) -> Vec<u8> {
    let size = look.size.clamp(16, 64) as usize;
    let colours = Ink::for_look(look, face.by_level);
    let mut canvas = Canvas::new(size);
    canvas.typeface = face.typeface;
    let face = Face { level: face.level.min(100), ..*face };
    match face.style {
        Style::Battery => battery(&mut canvas, &face, &colours),
        Style::Digits => digits(&mut canvas, &face, &colours),
        Style::Gauge => gauge(&mut canvas, &face, &colours),
        Style::Ring => ring(&mut canvas, &face, &colours),
        Style::Device => device(&mut canvas, &face, &colours),
        Style::Tile => tile(&mut canvas, &face, &colours),
        Style::Plate => plate(&mut canvas, &face, &colours),
        Style::BatteryPlate => battery_plate(&mut canvas, &face, &colours),
        Style::Bar => bar(&mut canvas, &face, &colours),
        Style::Upright => upright(&mut canvas, &face, &colours),
        Style::Cells => cells(&mut canvas, &face, &colours),
        Style::Segments => segments(&mut canvas, &face, &colours),
        Style::Pie => pie(&mut canvas, &face, &colours),
    }
    canvas.pixels
}

/// A battery's outline, its corners cut, every other pixel of it when the
/// device is away; with its tip, green while charging.  Returns the inside.
fn battery_outline(canvas: &mut Canvas, face: &Face, colours: &Ink, top: usize, tip_h: usize) -> (usize, usize, usize, usize) {
    let size = canvas.size;
    let away = face.charge == Charge::Offline;
    let edge = if away { colours.faint } else { colours.ink };
    let line = if size >= 32 { 2 } else { 1 };
    let tip_w = (size as f32 / 14.0).round().max(1.0) as usize;
    let x1 = size - tip_w - (size as f32 / 32.0).round().max(1.0) as usize;
    let (y0, y1) = (top, size - top);
    for x in 1..x1 - 1 {
        if !(away && x % 2 == 1) {
            for k in 0..line {
                canvas.put(x, y0 + k, edge);
                canvas.put(x, y1 - 1 - k, edge);
            }
        }
    }
    for y in y0 + 1..y1 - 1 {
        if !(away && y % 2 == 1) {
            for k in 0..line {
                canvas.put(k, y, edge);
                canvas.put(x1 - 1 - k, y, edge);
            }
        }
    }
    let tip_y = (size - tip_h) / 2;
    canvas.rect(size - tip_w, tip_y, tip_w, tip_h, if face.charge == Charge::Charging { colours.charging } else { edge });
    (line, y0 + line, x1 - 2 * line, y1 - y0 - 2 * line)
}

/// The fill's width for the level, at least a pixel.
fn filled(width: usize, level: u8) -> usize {
    ((width as f32 * f32::from(level) / 100.0).round() as usize).clamp(1, width)
}

/// See-through, so Mica's tint shows through it as through the taskbar;
/// stronger when something needs looking at.
fn tint(face: &Face, colours: &Ink) -> [u8; 4] {
    let mut alpha = match face.charge {
        Charge::Normal => 0.24,
        Charge::Low | Charge::Charging => 0.34,
        Charge::Offline => 0.14,
    };
    if colours.strong && face.charge != Charge::Normal {
        alpha += 0.16;
    }
    with_alpha(colours.tone(face), alpha)
}

/// A battery with the number inside it.  Large makes the battery as tall as
/// the icon, for the number to be twice as tall.
fn battery(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let size = canvas.size as f32;
    let (top, tip_h) = if face.large { ((size * 0.06).round() as usize, (size * 0.4).round() as usize) } else { ((size * 0.15).round() as usize, (size * 0.34).round().max(3.0) as usize) };
    let (x, y, w, h) = battery_outline(canvas, face, colours, top, tip_h);
    if label(face) == FULL {
        // A battery in a battery would be one too many: it fills solid.
        let gap = usize::from(canvas.size >= 20);
        canvas.rect(x + gap, y + gap, w - 2 * gap, h - 2 * gap, colours.tone(face));
        return;
    }
    canvas.rect(x, y, filled(w, face.level), h, tint(face, colours));
    // A gap to the outline; at the smallest sizes a full battery has no room
    // for "100" and says so by being full.
    let pad = if face.large { 1 } else { (size / 12.0).round().max(1.0) as usize };
    centred_number(canvas, &label(face), (x + pad, y + pad, w - 2 * pad, h - 2 * pad), face.large, colours.tone(face));
}

/// The number alone, in the state's colour.
fn digits(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let size = canvas.size;
    centred_number(canvas, &label(face), (0, 0, size, size), face.large, colours.tone(face));
}

/// A battery filled solid to the level, a bolt on it while charging. No
/// number: the tooltip has it.
fn gauge(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let size = canvas.size as f32;
    let (x, y, w, h) = battery_outline(canvas, face, colours, (size * 0.2).round() as usize, (size * 0.34).round().max(3.0) as usize);
    // A pixel's gap inside the outline where there is room for one.
    let gap = usize::from(canvas.size >= 20);
    let (x, y, w, h) = (x + gap, y + gap, w - 2 * gap, h - 2 * gap);
    canvas.rect(x, y, filled(w, face.level), h, colours.tone(face));
    if face.charge == Charge::Charging {
        let scale = (h / 8).max(1);
        let bolt = (x + (w.saturating_sub(5 * scale)) / 2, y + (h.saturating_sub(8 * scale)) / 2);
        canvas.bolt(bolt.0, bolt.1, scale, colours.ink);
    }
}

/// The number in a ring that fills clockwise from the top with the level.
fn ring(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let size = canvas.size as f32;
    let c = size / 2.0;
    let thickness = if face.large { (size / 16.0).max(1.0) } else { (size / 8.0).max(2.0) };
    let (outer, inner) = (c - 0.25, c - 0.25 - thickness);
    let reach = f32::from(face.level) / 100.0 * std::f32::consts::TAU;
    let on_ring = |x: f32, y: f32| {
        let d = ((x - c).powi(2) + (y - c).powi(2)).sqrt();
        (inner..=outer).contains(&d)
    };
    let angle = |x: f32, y: f32| (x - c).atan2(c - y).rem_euclid(std::f32::consts::TAU);
    let track = if colours.ink[0] > 128 { with_alpha(colours.ink, 0.2) } else { with_alpha(colours.ink, 0.16) };
    canvas.shape(track, |x, y| on_ring(x, y) && angle(x, y) > reach);
    canvas.shape(colours.tone(face), |x, y| on_ring(x, y) && angle(x, y) <= reach);
    // The biggest number whose corners stay inside the ring.
    let text = label(face);
    let room = inner - if face.large { 0.0 } else { 0.5 };
    let ink = if face.charge == Charge::Offline { colours.faint } else { colours.ink };
    if text == TICK {
        // In the largest square inside the ring.
        let side = (room * std::f32::consts::SQRT_2).floor() as usize;
        let at = (canvas.size - side) / 2;
        tick(canvas, (at, at, side, side), ink);
        return;
    }
    if canvas.typeface != Typeface::PIXEL && text != FULL {
        // A box whose corners touch the inside of the ring, wider than tall
        // as numbers are.
        let (w, h) = ((room * 1.7) as usize, (room * 1.05) as usize);
        let at = ((canvas.size - w) / 2, (canvas.size - h) / 2);
        if set_number(canvas, &text, (at.0, at.1, w, h), face.large, ink) {
            return;
        }
    }
    if text == FULL {
        // The widest battery inside the ring, 0.6 as tall as wide.
        let w = (room / (0.25f32 + 0.09).sqrt()).floor() as usize;
        let h = w * 6 / 10;
        full_battery(canvas, ((canvas.size - w) / 2, (canvas.size - h) / 2, w, h), ink);
        return;
    }
    let mut best: Option<((usize, usize), usize)> = None;
    for sx in 1usize..=8 {
        let gap = if face.large { sx.div_ceil(2) } else { sx };
        for sy in sx..=if face.large { 2 * sx } else { sx } {
            let (w, h) = (text_width(&text, sx, gap) as f32, (5 * sy) as f32);
            if (w / 2.0).hypot(h / 2.0) <= room && best.is_none_or(|((bx, by), _)| sx * sy > bx * by) {
                best = Some(((sx, sy), gap));
            }
        }
    }
    if let Some(((sx, sy), gap)) = best {
        let (w, h) = (text_width(&text, sx, gap), 5 * sy);
        canvas.number(&text, (canvas.size - w) / 2, (canvas.size - h) / 2, (sx, sy), gap, ink);
    }
}

/// Signed distance from (x, y) to a rounded rectangle: below 0 inside.
fn rounded_rect(x: f32, y: f32, (left, top, right, bottom): (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
    let (hw, hh) = ((right - left) / 2.0 - radius, (bottom - top) / 2.0 - radius);
    let (dx, dy) = ((x - cx).abs() - hw, (y - cy).abs() - hh);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// What the device is, in the taskbar's ink, with a level bar under it.
fn device(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size as f32;
    let edge = if face.charge == Charge::Offline { colours.faint } else { colours.ink };
    let line = (s / 16.0).max(1.0) * 1.1;
    let stroke = |d: f32| d.abs() <= line / 2.0;
    match face.kind {
        Kind::Mouse => {
            let body = (s * 0.29, s * 0.03, s * 0.71, s * 0.72);
            canvas.shape(edge, |x, y| stroke(rounded_rect(x, y, body, s * 0.2)) || ((x - s / 2.0).abs() <= line / 2.0 && y < s * 0.3));
        }
        Kind::Keyboard => {
            let body = (s * 0.04, s * 0.2, s * 0.96, s * 0.7);
            canvas.shape(edge, |x, y| stroke(rounded_rect(x, y, body, s * 0.08)));
            // Two rows of keys and a space bar.
            let key = (s / 10.0).max(1.0);
            for row in 0..2 {
                let ky = s * 0.3 + row as f32 * s * 0.13;
                for k in 0..5 {
                    let kx = s * 0.16 + k as f32 * s * 0.155;
                    canvas.shape(edge, |x, y| (kx..kx + key).contains(&x) && (ky..ky + key).contains(&y));
                }
            }
            canvas.shape(edge, |x, y| (s * 0.3..s * 0.7).contains(&x) && (s * 0.56..s * 0.56 + key).contains(&y));
        }
        Kind::Headset => {
            let (cx, cy, r) = (s / 2.0, s * 0.42, s * 0.36);
            canvas.shape(edge, |x, y| y <= cy && ((x - cx).hypot(y - cy) - r).abs() <= line / 2.0);
            for left in [s * 0.08, s * 0.72] {
                canvas.shape(edge, |x, y| rounded_rect(x, y, (left, s * 0.38, left + s * 0.2, s * 0.72), s * 0.06) <= 0.0);
            }
        }
        Kind::Other => {
            canvas.shape(edge, |x, y| stroke(rounded_rect(x, y, (s * 0.18, s * 0.06, s * 0.82, s * 0.7), s * 0.12)));
        }
    }
    // The bar: a faint track, filled to the level in the state's colour.
    let bar_h = (s / 6.0).round().max(2.0);
    let (top, bottom) = (s - bar_h - (s / 32.0).floor(), s - (s / 32.0).floor());
    let track = with_alpha(colours.ink, if colours.ink[0] > 128 { 0.22 } else { 0.16 });
    let reach = s * 0.06 + (s * 0.88) * f32::from(face.level) / 100.0;
    let bar = (s * 0.06, top, s * 0.94, bottom);
    canvas.shape(track, |x, y| rounded_rect(x, y, bar, bar_h / 2.0) <= 0.0 && x > reach);
    canvas.shape(colours.tone(face), |x, y| rounded_rect(x, y, bar, bar_h / 2.0) <= 0.0 && x <= reach);
}

/// The number on a rounded tile: a light tint of the ink when all is well,
/// solid red when low and green while charging.
fn tile(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size as f32;
    let (fill, ink) = match face.charge {
        Charge::Normal if colours.levels.is_some() => (colours.tone(face), if colours.ink[0] > 128 { [15, 20, 16, 255] } else { [255, 255, 255, 255] }),
        Charge::Normal => (with_alpha(colours.ink, if colours.ink[0] > 128 { 0.16 } else { 0.1 }), colours.ink),
        Charge::Offline => (with_alpha(colours.ink, if colours.ink[0] > 128 { 0.08 } else { 0.06 }), colours.faint),
        Charge::Low => (colours.low, colours.on_low),
        Charge::Charging => (colours.charging, colours.on_charging),
    };
    canvas.shape(fill, |x, y| rounded_rect(x, y, (0.0, 0.0, s, s), s * 0.22) <= 0.0);
    let pad = if face.large { 1 } else { (s / 8.0).round() as usize };
    let size = canvas.size;
    centred_number(canvas, &label(face), (pad, pad, size - 2 * pad, size - 2 * pad), face.large, ink);
}

/// A plate's colours on its backdrop: the plate, if any, and the number,
/// red to green by the level in fifths; red too whenever the low-battery
/// warning is due, grey for a device that is away.
fn plate_colours(face: &Face, colours: &Ink) -> (Option<[u8; 4]>, [u8; 4]) {
    let away = face.charge == Charge::Offline;
    let (body, dark) = match face.backdrop {
        Backdrop::Dark => (Some([24, 27, 24, if away { 150 } else { 255 }]), true),
        Backdrop::Light => (Some([250, 250, 250, if away { 150 } else { 255 }]), false),
        // On the taskbar itself: its own theme says which colours read.
        Backdrop::Clear => (None, colours.ink[0] > 128),
    };
    let levels = if dark { PLATE_LEVELS } else { LIGHT_LEVELS };
    let ink = match face.charge {
        Charge::Offline if face.backdrop == Backdrop::Clear => colours.faint,
        Charge::Offline if dark => [150, 150, 150, 255],
        Charge::Offline => [130, 130, 130, 255],
        Charge::Low => levels[0],
        _ => levels[band(face.level)],
    };
    (body, ink)
}

/// A bold number on a plate, ringed in green while charging.
fn plate(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size as f32;
    let whole = (0.0, 0.0, s, s);
    let radius = s * 0.18;
    let (body, ink) = plate_colours(face, colours);
    if let Some(body) = body {
        canvas.shape(body, |x, y| rounded_rect(x, y, whole, radius) <= 0.0);
    }
    if face.charge == Charge::Charging {
        let line = (s / 16.0).max(1.0);
        let green = if body.is_some_and(|b| b[0] > 128) || (body.is_none() && colours.ink[0] < 128) { LIGHT_LEVELS[4] } else { PLATE_LEVELS[4] };
        canvas.shape(green, |x, y| (-line..=0.0).contains(&rounded_rect(x, y, whole, radius)));
    }
    // A pixel's margin, two inside the green ring.
    let pad = if face.charge == Charge::Charging { (s / 8.0).round().max(2.0) as usize } else { (s / 16.0).round().max(1.0) as usize };
    let size = canvas.size;
    centred_number(canvas, &label(face), (pad, pad, size - 2 * pad, size - 2 * pad), face.large, ink);
}

/// The charging bolt of razer-taskbar's icon on a 16 by 16 grid: a zigzag
/// of two-cell steps, by row from 6 to 14, the left cell of each.
const BOLT_STEPS: [usize; 9] = [13, 12, 11, 10, 11, 12, 11, 10, 9];

fn in_bolt(gx: isize, gy: isize) -> bool {
    (6..=14).contains(&gy) && {
        let left = BOLT_STEPS[(gy - 6) as usize] as isize;
        (left..left + 2).contains(&gx)
    }
}

/// The battery plate's outline while charging, when it says so instead of
/// the bolt: yellow on a dark plate or taskbar, amber on a light one.
const CHARGING_YELLOW: [u8; 4] = [247, 220, 40, 255];
const CHARGING_AMBER: [u8; 4] = [214, 150, 0, 255];

/// razer-taskbar's numeric icon, drawn on a 16 by 16 grid scaled to the
/// icon: a terminal on top, a plate with an outline in the number's colour,
/// the number filling it, and while charging a yellow bolt across the lower
/// right, edged in black that cuts through what is under it.  On the
/// see-through backdrop the edge is cut out of the icon instead, so the
/// taskbar shows through it as through the rest.  Or, as chosen, the bolt
/// is left out and the outline turns yellow, so the number stays whole.
fn battery_plate(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let size = canvas.size;
    let unit = size as f32 / 16.0;
    // The pixel at grid position `v`.
    let at = |v: f32| (v * unit).round() as usize;
    let (body, ink) = plate_colours(face, colours);
    let mut edge = if face.charge == Charge::Offline && face.backdrop != Backdrop::Clear { with_alpha(ink, 0.7) } else { ink };
    let bolt = face.charge == Charge::Charging && face.charge_mark == ChargeMark::Bolt;
    if face.charge == Charge::Charging && face.charge_mark == ChargeMark::Outline {
        // Yellow on a dark ground; amber on a light one, where yellow all
        // but vanishes into white.
        let light_ground = match face.backdrop {
            Backdrop::Dark => false,
            Backdrop::Light => true,
            Backdrop::Clear => colours.ink[0] < 128,
        };
        edge = if light_ground { CHARGING_AMBER } else { CHARGING_YELLOW };
    }
    let line = at(1.0).max(1);
    // The terminal, half the body's width, a row tall.
    canvas.rect(at(6.0), 0, at(10.0) - at(6.0), line, edge);
    let top = line;
    if let Some(body) = body {
        canvas.rect(0, top, size, size - top, body);
    }
    canvas.rect(0, top, size, line, edge);
    canvas.rect(0, size - line, size, line, edge);
    canvas.rect(0, top, line, size - top, edge);
    canvas.rect(size - line, top, line, size - top, edge);
    // A pixel's margin inside the outline, so no digit runs into it.
    let pad = line;
    let (x, y, w, h) = (line + pad, top + line + pad, size - 2 * (line + pad), size - top - 2 * (line + pad));
    centred_number(canvas, &label(face), (x, y, w, h), face.large, ink);
    if bolt {
        let (yellow, border) = match face.backdrop {
            Backdrop::Clear if colours.ink[0] < 128 => ([215, 160, 0, 255], None),
            Backdrop::Clear => ([247, 241, 80, 255], None),
            _ => ([247, 241, 80, 255], Some([0, 0, 0, 255])),
        };
        for py in 0..size {
            for px in 0..size {
                let (gx, gy) = (((px as f32 + 0.5) / unit) as isize, ((py as f32 + 0.5) / unit) as isize);
                if in_bolt(gx, gy) {
                    canvas.put(px, py, yellow);
                } else if (-1..=1).any(|dy| (-1..=1).any(|dx| in_bolt(gx + dx, gy + dy))) {
                    canvas.put(px, py, border.unwrap_or([0, 0, 0, 0]));
                }
            }
        }
    }
}

/// A faint track for the part of a bar the level does not reach.
fn track(colours: &Ink) -> [u8; 4] {
    with_alpha(colours.ink, if colours.ink[0] > 128 { 0.25 } else { 0.18 })
}

/// The number, as big as the icon allows over a bar along its bottom that
/// is filled to the level: the bar says at a glance what the number says
/// exactly.
fn bar(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size;
    let bar_h = (s as f32 / 5.0).round().max(3.0) as usize;
    let top = s - bar_h;
    let tone = colours.tone(face);
    canvas.rect(0, top, s, bar_h, if face.charge == Charge::Offline { with_alpha(colours.ink, 0.1) } else { track(colours) });
    canvas.rect(0, top, filled(s, face.level), bar_h, tone);
    centred_number(canvas, &label(face), (0, 0, s, top - 1), face.large, tone);
}

/// A battery standing up, its tip at the top, filled from the bottom; the
/// tip green while charging.
fn upright(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let edge = if face.charge == Charge::Offline { colours.faint } else { colours.ink };
    let tip_h = (canvas.size as f32 / 10.0).round().max(1.0) as usize;
    let (ix, iy, iw, ih) = upright_outline(canvas, face, colours, edge, tip_h);
    // A pixel's gap inside the outline, so the fill reads as a level.
    let (ix, iy, iw, ih) = (ix + 1, iy + 1, iw - 2, ih - 2);
    let fill = filled(ih, face.level);
    canvas.rect(ix, iy + ih - fill, iw, fill, colours.tone(face));
}

/// An upright battery with four bars in it, lit from the bottom one for
/// each full fifth of the charge: none under 20%, all four from 80%.  The
/// outline turns red when the battery is low, as there may be no bar lit.
fn cells(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size;
    let edge = match face.charge {
        Charge::Offline => colours.faint,
        Charge::Low => colours.low,
        _ => colours.ink,
    };
    // A short tip leaves the body room for four bars of two pixels at 16.
    let tip_h = (s / 12).max(1);
    let (ix, iy, iw, ih) = upright_outline(canvas, face, colours, edge, tip_h);
    let gap = (s / 16).max(1);
    let bar_h = (ih - 2 * gap - 3 * gap) / 4;
    let used = 4 * bar_h + 3 * gap;
    let bottom = iy + ih - (ih - used) / 2;
    let lit = usize::from(face.level / 20).min(4);
    let off = if face.charge == Charge::Offline { with_alpha(colours.ink, 0.08) } else { track(colours) };
    for k in 0..4 {
        let top = bottom - (k + 1) * bar_h - k * gap;
        canvas.rect(ix + gap, top, iw - 2 * gap, bar_h, if k < lit { colours.tone(face) } else { off });
    }
}

/// An upright battery's outline, dotted when the device is away, its tip
/// green while charging.  Returns the inside.
fn upright_outline(canvas: &mut Canvas, face: &Face, colours: &Ink, edge: [u8; 4], tip_h: usize) -> (usize, usize, usize, usize) {
    let s = canvas.size;
    let away = face.charge == Charge::Offline;
    let line = if s >= 32 { 2 } else { 1 };
    let w = ((s as f32 * 0.62).round() as usize).max(8);
    let x0 = (s - w) / 2;
    let tip_w = w / 2;
    canvas.rect(x0 + (w - tip_w) / 2, 0, tip_w, tip_h, if face.charge == Charge::Charging { colours.charging } else { edge });
    let (y0, y1) = (tip_h, s);
    for x in x0 + 1..x0 + w - 1 {
        if !(away && x % 2 == 1) {
            for k in 0..line {
                canvas.put(x, y0 + k, edge);
                canvas.put(x, y1 - 1 - k, edge);
            }
        }
    }
    for y in y0 + 1..y1 - 1 {
        if !(away && y % 2 == 1) {
            for k in 0..line {
                canvas.put(x0 + k, y, edge);
                canvas.put(x0 + w - 1 - k, y, edge);
            }
        }
    }
    (x0 + line, y0 + line, w - 2 * line, y1 - y0 - 2 * line)
}

/// Four bars rising from left to right, lit one a quarter of the charge,
/// the rest faint; like the signal meter beside the clock.
fn segments(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size;
    let gap = (s / 16).max(1);
    let bw = (s - 3 * gap) / 4;
    let left = (s - (4 * bw + 3 * gap)) / 2;
    let lit = if face.level == 0 { 0 } else { usize::from(face.level).div_ceil(25) };
    let off = if face.charge == Charge::Offline { with_alpha(colours.ink, 0.1) } else { track(colours) };
    for k in 0..4 {
        let h = (s * (k + 1)).div_ceil(4).max(3);
        canvas.rect(left + k * (bw + gap), s - h, bw, h, if k < lit { colours.tone(face) } else { off });
    }
}

/// A circle in the ink, filled inside like a pie clockwise from the top.
fn pie(canvas: &mut Canvas, face: &Face, colours: &Ink) {
    let s = canvas.size as f32;
    let c = s / 2.0;
    let line = (s / 16.0).max(1.0);
    let edge = if face.charge == Charge::Offline { colours.faint } else { colours.ink };
    let (outer, inner) = (c - 0.25, c - 0.25 - line);
    let reach = f32::from(face.level) / 100.0 * std::f32::consts::TAU;
    let angle = |x: f32, y: f32| (x - c).atan2(c - y).rem_euclid(std::f32::consts::TAU);
    canvas.shape(edge, |x, y| (inner..=outer).contains(&(x - c).hypot(y - c)));
    let slice = inner - (s / 16.0).max(1.0);
    canvas.shape(colours.tone(face), |x, y| (x - c).hypot(y - c) <= slice && angle(x, y) <= reach);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: Look = Look { dark: true, apps_dark: true, accent: None, size: 24 };
    const LIGHT: Look = Look { dark: false, apps_dark: false, accent: None, size: 24 };

    fn face(level: u8, charge: Charge) -> Face {
        Face { level, charge, style: Style::Battery, large: false, kind: Kind::Mouse, by_level: false, full: Full::Number, backdrop: Backdrop::Dark, charge_mark: ChargeMark::Bolt, typeface: Typeface::PIXEL }
    }

    fn pixel(pixels: &[u8], size: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * size + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    }

    fn colours(pixels: &[u8]) -> Vec<[u8; 4]> {
        pixels.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
    }

    /// How many rows of an icon have `colour` in them: how tall its number is.
    fn rows_with(pixels: &[u8], size: usize, colour: [u8; 4]) -> usize {
        (0..size).filter(|&y| (0..size).any(|x| pixel(pixels, size, x, y) == colour)).count()
    }

    #[test]
    fn a_battery_icon_is_an_outline_in_the_taskbars_ink_with_its_level_inside() {
        // At 24 px: the body is x 0..21 and y 4..20, the tip at x 22..24.
        let pixels = battery_rgba(&face(42, Charge::Normal), &DARK);
        assert_eq!(pixels.len(), 24 * 24 * 4);
        // Nothing above the battery, and its corners cut.
        assert_eq!(pixel(&pixels, 24, 10, 1)[3], 0);
        assert_eq!(pixel(&pixels, 24, 0, 4)[3], 0);
        assert_eq!(pixel(&pixels, 24, 5, 4), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixels, 24, 23, 12), [255, 255, 255, 255]);
        // "4" in 2-pixel strokes from (4, 7), its middle column one pixel:
        // a bar down its left, a gap beside.
        assert_eq!(pixel(&pixels, 24, 4, 7), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixels, 24, 5, 11), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixels, 24, 7, 7), [255, 255, 255, 255]);
        // The gap shows the fill, a see-through tint, up to 42% of the body.
        assert_eq!(pixel(&pixels, 24, 6, 7), [255, 255, 255, 61]);
        assert_eq!(pixel(&pixels, 24, 3, 7), [255, 255, 255, 61]);
        assert_eq!(pixel(&pixels, 24, 15, 18)[3], 0);
    }

    #[test]
    fn a_light_taskbar_gets_dark_ink_and_darker_state_colours() {
        let pixels = battery_rgba(&face(42, Charge::Normal), &LIGHT);
        assert_eq!(pixel(&pixels, 24, 5, 4), [26, 26, 26, 255]);
        assert!(colours(&battery_rgba(&face(9, Charge::Low), &LIGHT)).contains(&[205, 38, 44, 255]));
    }

    #[test]
    fn charging_turns_the_tip_green_and_an_absent_device_is_dotted() {
        let charging = battery_rgba(&face(60, Charge::Charging), &DARK);
        assert_eq!(pixel(&charging, 24, 23, 12), [70, 214, 44, 255]);
        let away = battery_rgba(&face(40, Charge::Offline), &DARK);
        assert_eq!(pixel(&away, 24, 2, 4), [255, 255, 255, 97]);
        assert_eq!(pixel(&away, 24, 3, 4)[3], 0);
    }

    #[test]
    fn a_full_battery_shows_100_at_every_size_with_a_narrow_one() {
        for look in [DARK, LIGHT] {
            for size in [16, 20, 24, 32] {
                for (style, large) in [(Style::Battery, false), (Style::Battery, true), (Style::Ring, true), (Style::Tile, false), (Style::Plate, false)] {
                    let low = battery_rgba(&Face { style, large, ..face(100, Charge::Low) }, &Look { size, ..look });
                    let ink = if style == Style::Plate { [255, 77, 77, 255] } else if look.dark { [255, 90, 95, 255] } else { [205, 38, 44, 255] };
                    let number = if matches!(style, Style::Ring | Style::Tile) { Ink::for_look(&look, false).on_low } else { ink };
                    let number = if style == Style::Ring { Ink::for_look(&look, false).ink } else { number };
                    assert!(rows_with(&low, size as usize, number) >= 5, "{style:?} large {large} at {size}, dark {}", look.dark);
                }
            }
        }
        assert_eq!(text_width("100", 1, 1), 9);
        assert_eq!(text_width("11", 1, 1), 7);
    }

    #[test]
    fn a_plate_colours_its_number_by_level_and_rings_itself_green_while_charging() {
        let plate = |level, charge| battery_rgba(&Face { style: Style::Plate, ..face(level, charge) }, &Look { size: 16, ..LIGHT });
        assert!(colours(&plate(85, Charge::Normal)).contains(&[68, 214, 44, 255]));
        assert!(colours(&plate(50, Charge::Normal)).contains(&[255, 214, 10, 255]));
        assert!(colours(&plate(30, Charge::Low)).contains(&[255, 77, 77, 255]));
        assert_eq!(pixel(&plate(50, Charge::Normal), 16, 8, 0), [24, 27, 24, 255]);
        assert_eq!(pixel(&plate(50, Charge::Charging), 16, 8, 0), [68, 214, 44, 255]);
        // Bold: digits two pixels wide at 16 px.
        assert!(rows_with(&plate(85, Charge::Normal), 16, [68, 214, 44, 255]) >= 10);
    }

    #[test]
    fn a_red_accent_on_the_taskbar_makes_the_low_colour_lighter() {
        let red = Look { accent: Some([196, 43, 28]), ..DARK };
        let blue = Look { accent: Some([0, 120, 212]), ..DARK };
        assert!(colours(&battery_rgba(&face(12, Charge::Low), &red)).contains(&[255, 170, 172, 255]));
        assert!(colours(&battery_rgba(&face(12, Charge::Low), &blue)).contains(&[255, 90, 95, 255]));
        assert_eq!(battery_rgba(&face(250, Charge::Offline), &DARK), battery_rgba(&face(100, Charge::Offline), &DARK));
    }

    #[test]
    fn large_numbers_are_taller_at_100_percent_scaling() {
        let small = Look { size: 16, ..DARK };
        // Low, so the number has a colour of its own: red, or the ink on a
        // red ring or tile.
        let (red, white) = ([255, 90, 95, 255], [255, 255, 255, 255]);
        for (style, number) in [(Style::Battery, red), (Style::Digits, red), (Style::Ring, white), (Style::Tile, white)] {
            let standard = battery_rgba(&Face { style, ..face(85, Charge::Low) }, &small);
            let large = battery_rgba(&Face { style, large: true, ..face(85, Charge::Low) }, &small);
            assert!(rows_with(&large, 16, number) >= 10, "{style:?}: {} rows", rows_with(&large, 16, number));
            // Tile's standard number fills it already.
            assert!(rows_with(&large, 16, number) >= rows_with(&standard, 16, number), "{style:?}");
            if style != Style::Tile {
                assert!(rows_with(&large, 16, number) > rows_with(&standard, 16, number), "{style:?}");
            }
        }
        // The number alone, large, is nearly as tall as the icon.
        assert!(rows_with(&battery_rgba(&Face { style: Style::Digits, large: true, ..face(85, Charge::Normal) }, &small), 16, white) >= 15);
    }

    #[test]
    fn every_style_draws_something_at_every_size_in_both_themes() {
        for size in [16, 20, 24, 32, 40] {
            for look in [Look { size, ..DARK }, Look { size, ..LIGHT }] {
                for style in Style::ALL {
                    for charge in [Charge::Normal, Charge::Low, Charge::Charging, Charge::Offline] {
                        for kind in [Kind::Mouse, Kind::Keyboard, Kind::Headset, Kind::Other] {
                            let pixels = battery_rgba(&Face { level: 100, charge, style, large: true, kind, by_level: true, full: Full::Battery, backdrop: Backdrop::Clear, charge_mark: ChargeMark::Bolt, typeface: Font::Arial.typeface(None) }, &look);
                            assert!(pixels.chunks(4).any(|p| p[3] > 0), "{style:?} {charge:?} at {size} with options");
                            let pixels = battery_rgba(&Face { level: 100, charge, style, large: false, kind, by_level: false, full: Full::Tick, backdrop: Backdrop::Light, charge_mark: ChargeMark::Bolt, typeface: Font::Impact.typeface(None) }, &look);
                            assert!(pixels.chunks(4).any(|p| p[3] > 0), "{style:?} {charge:?} at {size} with a tick");
                            let pixels = battery_rgba(&Face { level: 3, charge, style, large: false, kind, by_level: false, full: Full::Number, backdrop: Backdrop::Dark, charge_mark: ChargeMark::Bolt, typeface: Typeface::PIXEL }, &look);
                            assert_eq!(pixels.len(), size as usize * size as usize * 4);
                            assert!(pixels.chunks(4).any(|p| p[3] > 0), "{style:?} {charge:?} at {size}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_battery_plate_is_razer_taskbars_icon_pixel_for_pixel() {
        let (green, plate, yellow, black) = ([68, 214, 44, 255], [24, 27, 24, 255], [247, 241, 80, 255], [0, 0, 0, 255]);
        let icon = |charge, backdrop| battery_rgba(&Face { style: Style::BatteryPlate, full: Full::Tick, backdrop, ..face(100, charge) }, &Look { size: 32, ..LIGHT });
        let full = icon(Charge::Normal, Backdrop::Dark);
        // Terminal 8 by 2 on top, centred; the outline 2 thick; the plate.
        assert_eq!(pixel(&full, 32, 11, 0)[3], 0);
        assert_eq!(pixel(&full, 32, 12, 0), green);
        assert_eq!(pixel(&full, 32, 19, 1), green);
        assert_eq!(pixel(&full, 32, 20, 1)[3], 0);
        assert_eq!(pixel(&full, 32, 0, 2), green);
        assert_eq!(pixel(&full, 32, 1, 31), green);
        assert_eq!(pixel(&full, 32, 3, 5), plate);
        // Charging: the bolt's steps, and its black edge through the outline.
        let charging = icon(Charge::Charging, Backdrop::Dark);
        assert_eq!(pixel(&charging, 32, 26, 12), yellow);
        assert_eq!(pixel(&charging, 32, 29, 13), yellow);
        assert_eq!(pixel(&charging, 32, 20, 18), yellow);
        assert_eq!(pixel(&charging, 32, 18, 29), yellow);
        assert_eq!(pixel(&charging, 32, 31, 12), black);
        assert_eq!(pixel(&charging, 32, 17, 31), black);
        assert_eq!(pixel(&charging, 32, 31, 20), green);
        // See-through: no plate, and the bolt's edge is cut out.
        let clear = icon(Charge::Charging, Backdrop::Clear);
        assert_eq!(pixel(&clear, 32, 3, 5)[3], 0);
        assert_eq!(pixel(&clear, 32, 31, 12)[3], 0);
        // Light: a light plate, darker colours.
        let light = icon(Charge::Normal, Backdrop::Light);
        assert_eq!(pixel(&light, 32, 3, 5), [250, 250, 250, 255]);
        assert_eq!(pixel(&light, 32, 12, 0), [24, 135, 12, 255]);
        // The outline follows the level, like the number.
        let half = battery_rgba(&Face { style: Style::BatteryPlate, ..face(50, Charge::Normal) }, &Look { size: 16, ..DARK });
        assert_eq!(pixel(&half, 16, 7, 0), [255, 214, 10, 255]);
    }

    #[test]
    fn a_charging_battery_plate_can_turn_yellow_instead_of_taking_a_bolt() {
        let icon = |backdrop, look: Look| {
            battery_rgba(&Face { style: Style::BatteryPlate, backdrop, charge_mark: ChargeMark::Outline, ..face(60, Charge::Charging) }, &Look { size: 32, ..look })
        };
        let on_dark = icon(Backdrop::Dark, LIGHT);
        // Terminal and outline yellow; no bolt, so the number is as it is
        // when not charging.
        assert_eq!(pixel(&on_dark, 32, 12, 0), CHARGING_YELLOW);
        assert_eq!(pixel(&on_dark, 32, 0, 12), CHARGING_YELLOW);
        assert_eq!(pixel(&on_dark, 32, 31, 12), CHARGING_YELLOW);
        let resting = battery_rgba(&Face { style: Style::BatteryPlate, ..face(60, Charge::Normal) }, &Look { size: 32, ..LIGHT });
        for y in 4..28 {
            for x in 4..28 {
                assert_eq!(pixel(&on_dark, 32, x, y), pixel(&resting, 32, x, y), "({x}, {y})");
            }
        }
        // Amber where the ground is light: a light plate, or a light taskbar
        // seen through.
        assert_eq!(pixel(&icon(Backdrop::Light, DARK), 32, 0, 12), CHARGING_AMBER);
        assert_eq!(pixel(&icon(Backdrop::Clear, LIGHT), 32, 0, 12), CHARGING_AMBER);
        assert_eq!(pixel(&icon(Backdrop::Clear, DARK), 32, 0, 12), CHARGING_YELLOW);
    }

    #[test]
    fn a_font_draws_the_number_smoothly_or_leaves_it_to_the_pixel_digits() {
        let small = Look { size: 16, ..DARK };
        let pixel = battery_rgba(&Face { style: Style::Digits, ..face(85, Charge::Normal) }, &small);
        for font in [Font::Arial, Font::SegoeUi, Font::Impact] {
            let typeface = font.typeface(None);
            let set = battery_rgba(&Face { style: Style::Digits, typeface, ..face(85, Charge::Normal) }, &small);
            if !font.installed() {
                // Not on this computer: the pixel digits instead.
                assert_eq!(set, pixel, "{typeface:?}");
                continue;
            }
            assert_ne!(set, pixel, "{typeface:?}");
            // Smooth: partly covered pixels along its edges.
            assert!(set.chunks(4).any(|p| p[3] > 0 && p[3] < 255), "{typeface:?}");
            // Large is taller.
            let large = battery_rgba(&Face { style: Style::Digits, typeface, large: true, ..face(85, Charge::Normal) }, &small);
            let rows = |px: &[u8]| (0..16).filter(|&y| (0..16).any(|x| px[(y * 16 + x) * 4 + 3] > 128)).count();
            assert!(rows(&large) > rows(&set), "{typeface:?}");
        }
        assert!(Font::Pixel.installed());
        // A file that is no font: the pixel digits.
        let junk = std::env::temp_dir().join("openrazer-studio-not-a-font.ttf");
        std::fs::write(&junk, b"not a font at all").unwrap();
        let typeface = Font::Custom.typeface(junk.to_str());
        assert_eq!(battery_rgba(&Face { style: Style::Digits, typeface, ..face(85, Charge::Normal) }, &small), pixel);
        std::fs::remove_file(junk).ok();
        // No custom font chosen: the pixel digits.
        assert_eq!(Font::Custom.typeface(None), Typeface::PIXEL);
    }

    #[test]
    fn installed_fonts_have_their_names() {
        // On Windows, or a system with fonts under /usr/share/fonts.
        let fonts = installed_fonts();
        if Font::Arial.installed() {
            assert!(fonts.iter().any(|f| f.name.contains("Bold")), "{} fonts", fonts.len());
        }
        assert!(fonts.iter().all(|f| !f.name.is_empty()));
    }

    #[test]
    fn colour_by_charge_goes_from_red_to_green_and_is_darker_on_light() {
        let coloured = |level, look| battery_rgba(&Face { style: Style::Digits, by_level: true, ..face(level, Charge::Normal) }, &look);
        assert!(colours(&coloured(90, DARK)).contains(&[68, 214, 44, 255]));
        assert!(colours(&coloured(50, DARK)).contains(&[255, 214, 10, 255]));
        assert!(colours(&coloured(50, LIGHT)).contains(&[150, 110, 0, 255]));
        assert!(colours(&coloured(10, LIGHT)).contains(&[205, 38, 44, 255]));
        // Without it, the ink.
        assert!(colours(&battery_rgba(&Face { style: Style::Digits, ..face(50, Charge::Normal) }, &DARK)).contains(&[255, 255, 255, 255]));
    }

    #[test]
    fn a_full_battery_can_be_a_tick_or_a_battery() {
        let full = |full| battery_rgba(&Face { style: Style::Digits, large: true, full, ..face(100, Charge::Normal) }, &Look { size: 16, ..DARK });
        assert_ne!(full(Full::Tick), full(Full::Number));
        // The tick's short stroke is low on the left, its long one high on the right.
        let tick = full(Full::Tick);
        assert!(pixel(&tick, 16, 2, 8)[3] > 128 && pixel(&tick, 16, 14, 3)[3] > 128 && pixel(&tick, 16, 2, 2)[3] == 0);
        // The battery: outline, a gap, solid inside, the tip at the right.
        let battery = full(Full::Battery);
        let white = [255, 255, 255, 255];
        assert_eq!(pixel(&battery, 16, 0, 8), white);
        assert_eq!(pixel(&battery, 16, 1, 8)[3], 0);
        assert_eq!(pixel(&battery, 16, 4, 8), white);
        assert_eq!(pixel(&battery, 16, 15, 8), white);
        assert_eq!(pixel(&battery, 16, 8, 1)[3], 0);
        // Under 100 the number stays.
        for symbol in [Full::Tick, Full::Battery] {
            assert_eq!(battery_rgba(&Face { full: symbol, ..face(99, Charge::Normal) }, &DARK), battery_rgba(&face(99, Charge::Normal), &DARK));
        }
    }

    #[test]
    fn the_level_styles_fill_as_far_as_the_charge() {
        let small = Look { size: 16, ..DARK };
        let lit = |style, level| colours(&battery_rgba(&Face { style, ..face(level, Charge::Charging) }, &small)).iter().filter(|&&c| c == [70, 214, 44, 255]).count();
        for style in [Style::Bar, Style::Upright, Style::Cells, Style::Segments, Style::Pie] {
            assert!(lit(style, 90) > lit(style, 30), "{style:?}");
            assert!(lit(style, 30) > 0, "{style:?}");
        }
        // Cells: a bar for each full fifth, none under 20%, so 0-19 look alike.
        // (The green tip while charging is five pixels at 16.)
        assert_eq!(lit(Style::Cells, 19), 5);
        assert!(lit(Style::Cells, 40) > lit(Style::Cells, 39));
        assert_eq!(lit(Style::Cells, 80), lit(Style::Cells, 100));
        // Four bars at 16 px, two pixels each, one apart.
        let rows = |level| rows_with(&battery_rgba(&Face { style: Style::Cells, ..face(level, Charge::Charging) }, &small), 16, [70, 214, 44, 255]);
        assert_eq!(rows(80), 8 + 1);
        // Four bars: a quarter each.
        assert!(lit(Style::Segments, 26) > lit(Style::Segments, 25));
        // The bar's number is as tall as a large number alone at 16 px.
        assert!(rows_with(&battery_rgba(&Face { style: Style::Bar, ..face(85, Charge::Normal) }, &small), 16, [255, 255, 255, 255]) >= 10);
    }

    #[test]
    fn the_number_only_styles_say_whether_the_size_matters() {
        assert!(Style::Battery.has_number() && Style::Ring.has_number());
        assert!(!Style::Gauge.has_number() && !Style::Device.has_number() && !Style::Pie.has_number());
        assert!(Style::Bar.has_number() && Style::Plate.has_number());
        assert_eq!(Kind::from_type("keypad"), Kind::Keyboard);
        assert_eq!(Kind::from_type("mousemat"), Kind::Other);
    }
}
