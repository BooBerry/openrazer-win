//! Settings: how Studio starts and behaves, the daemon, repair and removal.
//!
//! One section at a time, picked in a menu down the left as in the web apps
//! people know; each section is groups of rows from `widgets`, so it is drawn
//! as a list or as cards, whichever look is chosen in the strip at the top.

use super::app::{scroll, App, Page};
use super::battery;
use crate::worker::{Command, DaemonState, Snapshot};
use crate::settings::Theme;
use egui::{vec2, Align, Frame, Layout, Margin, RichText, Stroke};
use openrazer_studio_core::i18n::Lang;
use openrazer_studio_core::install::{self, COMMUNITY, REPOSITORY};
use openrazer_studio_core::theme::{self, icon};
use openrazer_studio_core::widgets::{self, Button, IconButton, Look, Standing};
use openrazer_studio_core::{t, tf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where people vote for the look to keep.
pub const LOOK_VOTE: &str = "https://github.com/Ar4ikov/openrazer-win/discussions/62";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    General,
    Startup,
    Notifications,
    Daemon,
    Maintenance,
    Experimental,
    About,
}

#[derive(Default)]
pub struct SettingsUi {
    pub section: Section,
}

impl SettingsUi {
    /// Open a section by the name the screenshot hook uses.
    pub fn open(&mut self, name: &str) {
        self.section = match name {
            "startup" => Section::Startup,
            "notifications" => Section::Notifications,
            "daemon" => Section::Daemon,
            "maintenance" => Section::Maintenance,
            "experimental" => Section::Experimental,
            "about" => Section::About,
            _ => Section::General,
        };
    }
}

fn sections() -> [(Section, &'static str, &'static str); 7] {
    [
        (Section::General, icon::SETTINGS, t("General")),
        (Section::Startup, icon::POWER, t("Startup and tray")),
        (Section::Notifications, icon::BELL, t("Notifications")),
        (Section::Daemon, icon::TOOLS, t("Daemon")),
        (Section::Maintenance, icon::WRENCH, t("Maintenance")),
        (Section::Experimental, icon::BULB, t("Experimental")),
        (Section::About, icon::INFO, t("About")),
    ]
}

fn uptime(seconds: f64) -> String {
    let s = seconds as u64;
    match s {
        0..=59 => tf("{} s", &[&s]),
        60..=3599 => tf("{} min", &[&(s / 60)]),
        _ => tf("{} h {} min", &[&(s / 3600), &(s % 3600 / 60)]),
    }
}

pub fn page(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    widgets::page_header(ui, t("Settings"), t("How Studio starts and behaves, and the daemon behind it."), |_| {});
    look_strip(app, ui);
    ui.add_space(theme::GAP);
    let items = sections();
    if ui.available_width() >= 760.0 {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(200.0, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_width(200.0);
                widgets::side_nav(ui, &items, &mut app.settings_ui.section);
            });
            ui.add_space(28.0);
            ui.vertical(|ui| section(app, ui, snap));
        });
    } else {
        // Too narrow for a menu beside the page: the sections as tabs above it.
        let tabs: Vec<(Section, &str)> = items.iter().map(|(s, _, label)| (*s, *label)).collect();
        widgets::tabs(ui, &tabs, &mut app.settings_ui.section);
        ui.add_space(theme::GAP);
        section(app, ui, snap);
    }
}

/// The two looks, and where to say which is better.
fn look_strip(app: &mut App, ui: &mut egui::Ui) {
    Frame::new()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::border()))
        .corner_radius(theme::RADIUS)
        .inner_margin(Margin::symmetric(14, 8))
        .show(ui, |ui| {
            let width = ui.available_width();
            // Right to left first, so that the words take what is left and are
            // cut short rather than pushing the switch out of the window.
            ui.allocate_ui_with_layout(vec2(width, 32.0), Layout::right_to_left(Align::Center), |ui| {
                ui.set_min_size(vec2(width, 32.0));
                ui.spacing_mut().item_spacing.x = 10.0;
                widgets::link_button(ui, t("Vote"), LOOK_VOTE);
                let mut look = app.settings.look;
                if widgets::segmented(ui, &[(Look::List, t("List").to_string()), (Look::Cards, t("Cards").to_string())], &mut look) {
                    app.settings.look = look;
                    app.save_settings();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    widgets::icon(ui, icon::LAYERS, 15.0, theme::accent());
                    ui.add(egui::Label::new(RichText::new(t("Studio has two layouts for now. Try both, then vote for the one to keep.")).size(13.0).color(theme::text_dim())).truncate());
                });
            });
        });
}

fn section(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    let (title, subtitle): (String, &str) = match app.settings_ui.section {
        Section::General => (t("General").into(), t("Language, profiles and updates.")),
        Section::Startup => (t("Startup and tray").into(), t("How Studio starts, and what it does with its window closed.")),
        Section::Notifications => (t("Notifications").into(), t("When and how Studio tells you a battery is low.")),
        Section::Daemon => (t("Daemon").into(), t("The background service that owns the devices. Studio is only a window onto it, so your lighting carries on with Studio closed.")),
        Section::Maintenance => (t("Maintenance").into(), t("A report for an issue, repairing Studio and removing it.")),
        Section::Experimental => (t("Experimental").into(), t("Features still being tried out. They are off until you turn them on, and may change or go.")),
        Section::About => (format!("OpenRazer Studio {VERSION}"), t("Razer device control without Synapse: a user-space port of OpenRazer to Windows. No account, no cloud, nothing sent anywhere.")),
    };
    scroll(ui, "settings", |ui| {
        widgets::reading_column(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new(title).font(theme::bold(20.0)));
            ui.add(egui::Label::new(RichText::new(subtitle).size(13.0).color(theme::text_dim())).wrap());
            ui.add_space(theme::GAP - 4.0);
            ui.spacing_mut().item_spacing.y = theme::GAP;
            match app.settings_ui.section {
                Section::General => general(app, ui),
                Section::Startup => startup(app, ui, snap),
                Section::Notifications => notifications(app, ui),
                Section::Daemon => daemon(app, ui, snap),
                Section::Maintenance => maintenance(app, ui, snap),
                Section::Experimental => experimental(app, ui, snap),
                Section::About => about(app, ui),
            }
        });
    });
}

fn language_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "简体中文",
        Lang::Ru => "Русский",
        Lang::En => "English",
        Lang::System => t("As Windows"),
    }
}

fn general(app: &mut App, ui: &mut egui::Ui) {
    widgets::group(ui, t("Interface"), |g| {
        let mut chosen = None;
        let current = app.settings.language;
        g.row(t("Language"), "", |ui| {
            widgets::select(ui, "language", language_name(current), 200.0, |ui| {
                for lang in [Lang::Zh, Lang::Ru, Lang::En, Lang::System] {
                    if widgets::option(ui, lang == current, language_name(lang)).clicked() {
                        chosen = Some(lang);
                    }
                }
            });
        });
        if let Some(language) = chosen {
            app.settings.language = language;
            openrazer_studio_core::i18n::set(language);
            // Chinese needs a font with CJK glyphs, and the language may have
            // just been switched to it.
            theme::install_fonts(g.ui.ctx());
            app.save_settings();
        }
        let mut theme_choice = app.settings.theme;
        g.row(t("Theme"), t("Auto follows the colour mode Windows has for apps, and switches with it."), |ui| {
            let options = [
                (Theme::Dark, t("Dark").to_string()),
                (Theme::Light, t("Light").to_string()),
                (Theme::Auto, t("Auto").to_string()),
            ];
            if widgets::segmented(ui, &options, &mut theme_choice) {
                app.settings.theme = theme_choice;
                app.save_settings();
            }
        });
        if crate::shell::mica_supported() {
            let mut mica = app.settings.mica;
            // The window is made see-through for Mica when it opens.
            let help = if mica == app.mica_now() {
                t("Windows 11's tinted backdrop behind the page, in either theme.")
            } else {
                t("Takes effect when Studio next starts.")
            };
            if g.toggle(t("Mica"), help, &mut mica) {
                app.settings.mica = mica;
                app.save_settings();
            }
        }
    });
    widgets::group(ui, t("Profiles"), |g| {
        let mut auto = app.settings.auto_switch;
        if g.toggle(t("Switch profiles by app"), t("Profiles linked to an app are applied while it is in front. Links are made on each device's Profiles tab."), &mut auto) {
            app.settings.auto_switch = auto;
            app.save_settings();
        }
    });
    widgets::group(ui, t("Updates"), |g| {
        let mut updates = app.settings.check_updates;
        if g.toggle(t("Look for updates"), t("About once a day, asks GitHub whether a newer release is out. Nothing is sent, and nothing is downloaded until you say so."), &mut updates) {
            app.settings.check_updates = updates;
            app.save_settings();
        }
        g.value(t("Version"), VERSION);
        g.actions(|ui| {
            if ui.add(Button::secondary(t("Updates")).icon(icon::SYNC)).clicked() {
                app.page = Page::Updates;
            }
        });
    });
}

fn startup(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    widgets::group(ui, t("At sign-in"), |g| {
        let mut autostart = app.autostart;
        let hint = match crate::daemon::autostart_taken() {
            Some(_) if !autostart => t("Something else starts at sign-in now (the classic control panel or the command line); turning this on takes over from it."),
            _ => t("Sits in the tray at sign-in and keeps your devices set up."),
        };
        if g.toggle(t("Start with Windows"), hint, &mut autostart) {
            match crate::daemon::set_autostart(autostart) {
                Ok(()) => app.autostart = autostart,
                Err(error) => app.toast(error, true),
            }
        }
    });
    widgets::group(ui, t("Window"), |g| {
        let mut tray = app.settings.close_to_tray;
        if g.toggle(t("Keep running in the tray when closed"), t("Closing the window hides it; quit from the tray icon. Needed for switching profiles by app."), &mut tray) {
            app.settings.close_to_tray = tray;
            app.save_settings();
        }
    });
    tray(app, ui, snap);
}

/// The devices in the tray: what each is called there, and whether it is there.
fn tray(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    let entries = battery::entries(snap);
    if entries.is_empty() {
        return;
    }
    widgets::group(ui, t("Batteries in the tray"), |g| {
        g.intro(t("What hovering over the tray icon and its menu show. Give a device a shorter name there, or leave it out."));
        let mut icons = app.settings.tray_battery_icons;
        if g.toggle(t("Battery icons"), t("An icon in the tray for each device shown here, showing its charge: red when low, green while charging, faded while it is away. It follows the taskbar's light or dark theme."), &mut icons) {
            app.settings.tray_battery_icons = icons;
            app.save_settings();
        }
        if icons {
            icon_style(app, g);
        }
        for entry in &entries {
            let listed = snap.devices.iter().any(|device| battery::key(snap, device) == entry.key);
            let level = entry.level.map_or("—".to_string(), |level| format!("{level:.0}%"));
            let state = match entry.seen {
                Some(at) if !entry.live => format!("{level}, {}", crate::batterylog::ago(at, crate::batterylog::now())),
                _ if entry.charging => format!("{level}, {}", t("charging")),
                _ => level,
            };
            let mut shown = !app.settings.tray_hidden.contains(&entry.key);
            let mut name = app.settings.tray_names.get(&entry.key).cloned().unwrap_or_default();
            let (mut changed, mut forget) = (false, false);
            g.row_wide(&entry.name, &state, 360.0, |ui| {
                // Right to left: the switch at the edge, like every other switch.
                changed |= widgets::toggle(ui, &mut shown).changed();
                // Only what isn't here: a device that is comes straight back.
                if !listed {
                    forget = ui.add(IconButton::new(icon::DELETE, t("Forget this device")).danger()).clicked();
                }
                changed |= widgets::text_field(ui, &mut name, &entry.name, 220.0).changed();
            });
            if changed {
                match shown {
                    true => app.settings.tray_hidden.remove(&entry.key),
                    false => app.settings.tray_hidden.insert(entry.key.clone()),
                };
                match name.trim().is_empty() {
                    true => app.settings.tray_names.remove(&entry.key),
                    false => app.settings.tray_names.insert(entry.key.clone(), name),
                };
                app.save_settings();
            }
            if forget {
                app.settings.tray_hidden.remove(&entry.key);
                app.settings.tray_names.remove(&entry.key);
                app.save_settings();
                app.send(Command::ForgetBattery(entry.key.clone()));
            }
        }
    });
}

/// The battery icons' style and number size, with a preview of them on the
/// taskbar as it is now.
fn icon_style(app: &mut App, g: &mut widgets::Group) {
    use crate::trayart::{Backdrop, ChargeMark, Full, Style};
    let name = |style: Style| match style {
        Style::Battery => t("Battery with number"),
        Style::Digits => t("Number only"),
        Style::Gauge => t("Battery gauge"),
        Style::Ring => t("Ring"),
        Style::Device => t("Device and level bar"),
        Style::Tile => t("Tile"),
        Style::Plate => t("Coloured number on a plate"),
        Style::BatteryPlate => t("Coloured number on a battery plate"),
        Style::Bar => t("Number and level bar"),
        Style::Upright => t("Upright battery"),
        Style::Cells => t("Upright battery with bars"),
        Style::Segments => t("Signal bars"),
        Style::Pie => t("Pie"),
    };
    let mut style = app.settings.tray_icon_style;
    g.row(t("Icon style"), t("How each device's charge is drawn in the tray."), |ui| {
        widgets::select(ui, "tray-icon-style", name(style), 220.0, |ui| {
            for option in Style::ALL {
                if widgets::option(ui, option == style, name(option)).clicked() {
                    style = option;
                }
            }
        });
    });
    if style != app.settings.tray_icon_style {
        app.settings.tray_icon_style = style;
        app.save_settings();
    }
    if style.has_number() {
        let mut large = app.settings.tray_icon_large;
        let options = [(false, t("Standard").to_string()), (true, t("Large").to_string())];
        g.row(t("Number size"), t("Windows sets the size of tray icons: 16 pixels at 100% scaling, on any screen. Large lets the number fill more of the icon."), |ui| {
            if widgets::segmented(ui, &options, &mut large) {
                app.settings.tray_icon_large = large;
                app.save_settings();
            }
        });
        icon_font(app, g);
        let mut full = app.settings.tray_icon_full;
        let options = [(Full::Number, t("Number").to_string()), (Full::Tick, t("Tick").to_string()), (Full::Battery, t("Battery").to_string())];
        g.row(t("At 100%"), t("What a fully charged device shows: 100 is three digits squeezed into the width of two, and small at 16 pixels."), |ui| {
            if widgets::segmented(ui, &options, &mut full) {
                app.settings.tray_icon_full = full;
                app.save_settings();
            }
        });
    } else {
        g.note(t("This style has no number: hover over the icon for the charge."));
    }
    let plated = matches!(style, Style::Plate | Style::BatteryPlate);
    if plated {
        let mut backdrop = app.settings.tray_icon_backdrop;
        let options = [(Backdrop::Dark, t("Dark").to_string()), (Backdrop::Light, t("Light").to_string()), (Backdrop::Clear, t("See-through").to_string())];
        g.row(t("Background"), t("What the number is drawn on. See-through leaves the plate out, so the taskbar and its Mica tint show through, and the colours follow its light or dark theme."), |ui| {
            if widgets::segmented(ui, &options, &mut backdrop) {
                app.settings.tray_icon_backdrop = backdrop;
                app.save_settings();
            }
        });
        if style == Style::BatteryPlate {
            let mut mark = app.settings.tray_icon_charge_mark;
            let options = [(ChargeMark::Bolt, t("Lightning bolt").to_string()), (ChargeMark::Outline, t("Yellow outline").to_string())];
            g.row(t("While charging"), t("A bolt over the number, as razer-taskbar draws it, or a yellow outline that leaves the number whole."), |ui| {
                if widgets::segmented(ui, &options, &mut mark) {
                    app.settings.tray_icon_charge_mark = mark;
                    app.save_settings();
                }
            });
        }
    } else {
        // The plates are coloured by charge already.
        let mut by_level = app.settings.tray_icon_by_level;
        if g.toggle(t("Colour by charge"), t("Red, orange, yellow, lime and green as the charge goes up, instead of the taskbar's own text colour."), &mut by_level) {
            app.settings.tray_icon_by_level = by_level;
            app.save_settings();
        }
    }
    let look = crate::shell::IconLook::chosen(&app.settings);
    g.row(t("Preview"), t("On your taskbar as it is now: 85%, low, charging, a device that is away, and a full one."), |ui| {
        icon_preview(ui, look);
    });
}

/// The number's font: a preset, or any font installed on the computer.
fn icon_font(app: &mut App, g: &mut widgets::Group) {
    use crate::trayart::Font;
    let name = |font: Font| match font {
        Font::Pixel => t("Pixel digits"),
        Font::Arial => t("Arial Bold, as in razer-taskbar"),
        Font::SegoeUi => t("Segoe UI Bold"),
        Font::Impact => t("Impact"),
        Font::Custom => t("Custom font"),
    };
    let mut font = app.settings.tray_icon_font;
    g.row(t("Font"), t("Pixel digits are the sharpest at 16 pixels; a font is smoother, as razer-taskbar draws its numbers."), |ui| {
        widgets::select(ui, "tray-icon-font", name(font), 220.0, |ui| {
            for option in Font::ALL.into_iter().filter(|f| f.installed()) {
                if widgets::option(ui, option == font, name(option)).clicked() {
                    font = option;
                }
            }
        });
    });
    if font != app.settings.tray_icon_font {
        app.settings.tray_icon_font = font;
        app.save_settings();
    }
    if font != Font::Custom {
        return;
    }
    let chosen = app.settings.tray_icon_custom_font.clone();
    let fonts = crate::trayart::installed_fonts();
    let shown = chosen.as_deref().and_then(|path| fonts.iter().find(|f| f.path == path)).map_or(t("Choose a font"), |f| f.name.as_str());
    let mut picked = None;
    g.row(t("Custom font"), t("Any font installed on this computer. Until one is chosen, the pixel digits are used."), |ui| {
        widgets::select(ui, "tray-icon-custom-font", shown, 260.0, |ui| {
            let id = egui::Id::unique("tray-icon-font-filter");
            let mut filter = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text(t("Search")).desired_width(f32::INFINITY));
            ui.data_mut(|d| d.insert_temp(id, filter.clone()));
            let filter = filter.to_lowercase();
            for f in fonts.iter().filter(|f| filter.is_empty() || f.name.to_lowercase().contains(&filter)) {
                if widgets::option(ui, chosen.as_deref() == Some(f.path.as_str()), &f.name).clicked() {
                    picked = Some(f.path.clone());
                }
            }
        });
    });
    if let Some(path) = picked {
        app.settings.tray_icon_custom_font = Some(path);
        app.save_settings();
    }
}

/// Five icons in `look` on a strip of the taskbar's colour, each pixel shown
/// as two, kept as a texture until the look changes.
fn icon_preview(ui: &mut egui::Ui, look: crate::shell::IconLook) {
    use crate::trayart::{battery_rgba, Charge, Face, Kind};
    let samples = [(85, Charge::Normal, Kind::Mouse), (12, Charge::Low, Kind::Headset), (60, Charge::Charging, Kind::Keyboard), (40, Charge::Offline, Kind::Mouse), (100, Charge::Normal, Kind::Keyboard)];
    let size = look.taskbar.size.clamp(16, 64) as usize;
    let (pad, gap) = (size / 2, size / 2);
    let (width, height) = (2 * pad + samples.len() * size + (samples.len() - 1) * gap, size + 2 * pad);
    let id = egui::Id::unique("tray-icon-preview");
    let key = format!("{look:?}");
    let cached = ui.ctx().data(|d| d.get_temp::<(String, egui::TextureHandle)>(id));
    let texture = match cached {
        Some((shown, texture)) if shown == key => texture,
        _ => {
            let bg = if look.taskbar.dark { [32.0, 32.0, 32.0] } else { [243.0, 243.0, 243.0] };
            let mut pixels = vec![egui::Color32::from_rgb(bg[0] as u8, bg[1] as u8, bg[2] as u8); width * height];
            for (n, (level, charge, kind)) in samples.into_iter().enumerate() {
                let icon = battery_rgba(&Face { level, charge, style: look.style, large: look.large, kind, by_level: look.by_level, full: look.full, backdrop: look.backdrop, charge_mark: look.charge_mark, typeface: look.typeface }, &look.taskbar);
                let left = pad + n * (size + gap);
                for y in 0..size {
                    for x in 0..size {
                        let i = (y * size + x) * 4;
                        let a = f32::from(icon[i + 3]) / 255.0;
                        let mix = |k: usize| (bg[k] * (1.0 - a) + f32::from(icon[i + k]) * a).round() as u8;
                        pixels[(pad + y) * width + left + x] = egui::Color32::from_rgb(mix(0), mix(1), mix(2));
                    }
                }
            }
            let image = egui::ColorImage::new([width, height], pixels);
            let texture = ui.ctx().load_texture("tray-icon-preview", image, egui::TextureOptions::NEAREST);
            ui.ctx().data_mut(|d| d.insert_temp(id, (key, texture.clone())));
            texture
        }
    };
    // Each icon pixel two screen pixels across, to be seen clearly.
    let scale = 2.0 / ui.ctx().pixels_per_point();
    ui.add(egui::Image::new(&texture).fit_to_exact_size(vec2(width as f32 * scale, height as f32 * scale)).corner_radius(4));
}

fn notifications(app: &mut App, ui: &mut egui::Ui) {
    let on = widgets::group(ui, t("Low battery"), |g| {
        let mut on = app.settings.low_battery_warning;
        if g.toggle(t("Warn about a low battery"), t("Once each time a device runs down. Studio has to be running, the tray will do."), &mut on) {
            app.settings.low_battery_warning = on;
            app.save_settings();
        }
        if !on {
            return false;
        }
        let (mut warn_at, mut rearm_at) = (f64::from(app.settings.low_battery_warn_at), f64::from(app.settings.low_battery_rearm_at));
        let mut changed = false;
        g.row_wide(t("Warn at"), "", 360.0, |ui| {
            changed |= widgets::slider_field(ui, "low-warn-at", &mut warn_at, battery::WARN_AT, 1.0, 0, "%", 88.0);
        });
        g.row_wide(t("Warn again after"), t("The charge a device has to reach before it is warned about again."), 360.0, |ui| {
            changed |= widgets::slider_field(ui, "low-rearm-at", &mut rearm_at, battery::REARM_AT, 1.0, 0, "%", 88.0);
        });
        if changed {
            app.settings.low_battery_warn_at = warn_at.round() as u8;
            // Further up than the warning, or a level wavering there would keep warning.
            app.settings.low_battery_rearm_at = rearm_at.round().max(warn_at.round() + 5.0) as u8;
            app.save_settings();
        }
        true
    });
    if !on {
        return;
    }
    widgets::group(ui, t("How you are told"), |g| {
        let mut popup = app.settings.low_battery_popup;
        if g.toggle(t("Show it on screen"), t("A small window over everything else, at the bottom of the main display. A click closes it."), &mut popup) {
            app.settings.low_battery_popup = popup;
            app.save_settings();
        }
        if popup {
            let mut seconds = f64::from(app.settings.low_battery_popup_seconds);
            g.row_wide(t("Stays for"), "", 360.0, |ui| {
                if widgets::slider_field(ui, "low-seconds", &mut seconds, battery::SECONDS, 1.0, 0, t("s"), 88.0) {
                    app.settings.low_battery_popup_seconds = seconds.round() as u16;
                    app.save_settings();
                }
            });
        }
        let mut system = app.settings.low_battery_system_notification;
        if g.toggle(t("Windows notification"), t("Shown by Windows itself, and silenced by Do not disturb."), &mut system) {
            app.settings.low_battery_system_notification = system;
            app.save_settings();
        }
    });
}

fn daemon(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    let (standing, state) = match &snap.daemon {
        DaemonState::Running(info) if info["state"] == "starting" => (Standing::Problem, t("Starting: finding devices")),
        DaemonState::Running(_) => (Standing::On, t("Running")),
        DaemonState::NotRunning(_) => (Standing::Problem, t("Not running")),
        DaemonState::Connecting => (Standing::Off, t("Connecting…")),
    };
    widgets::switched_group(ui, t("State"), standing, state, None, |g| match &snap.daemon {
        DaemonState::Running(info) => {
            let version = info["version"].as_str().unwrap_or("?");
            let handled = snap.keys["devices"].as_array().map_or(0, |d| d.iter().filter(|x| x["handled"] == true).count());
            g.facts(&[
                (t("Version"), version.to_string()),
                (t("Up for"), uptime(info["uptime"].as_f64().unwrap_or(0.0))),
                (t("Devices"), format!("{}", info["devices"])),
                (t("Macro keys"), if snap.keys["running"] == true { tf("on: {} keyboard(s) handled", &[&handled]) } else { t("off").into() }),
            ]);
            g.value(t("Device data"), &tf("from OpenRazer {}", &[&info["upstream"].as_str().unwrap_or("?")]));
            g.value(t("Process"), &format!("{}", info["pid"]));
            if version != "?" && version != VERSION {
                g.warning(&tf("The daemon is version {}; Studio is {}. If you just upgraded, restart the daemon.", &[&version, &VERSION]));
            }
            if let Some(pending) = info["pending"].as_array().filter(|p| !p.is_empty()) {
                let names: Vec<&str> = pending.iter().filter_map(|p| p.as_str()).collect();
                g.value(t("Waiting for"), &tf("{} (found, not answering yet; retrying)", &[&names.join(", ")]));
            }
            let busy = snap.busy;
            g.actions(|ui| {
                if ui.add(Button::secondary(t("Restart")).icon(icon::REFRESH)).clicked() {
                    app.send(Command::RestartDaemon);
                }
                if ui.add(Button::secondary(t("Stop")).icon(icon::POWER)).clicked() {
                    app.send(Command::StopDaemon);
                }
                if ui.add(Button::secondary(t("Look for devices")).icon(icon::DEVICES)).clicked() {
                    app.send(Command::Rescan);
                }
                if busy {
                    ui.add(egui::Spinner::new().size(14.0).color(theme::text_faint()));
                }
            });
        }
        DaemonState::NotRunning(reason) => {
            g.warning(reason);
            g.actions(|ui| {
                if ui.add(Button::primary(t("Start the daemon")).icon(icon::PLAY)).clicked() {
                    app.send(Command::StartDaemon);
                }
            });
        }
        DaemonState::Connecting => g.intro(t("Connecting to the daemon…")),
    });
    widgets::group(ui, t("Files"), |g| {
        g.row(t("The daemon's log"), t("What it did and what went wrong. Attach it to an issue when something does not work."), |ui| {
            if ui.add(Button::secondary(t("Open")).icon(icon::TEXT)).clicked() {
                let _ = std::process::Command::new("notepad").arg(crate::daemon::log_path()).spawn();
            }
        });
        g.row(t("The data folder"), t("Profiles, macros and settings."), |ui| {
            if ui.add(Button::secondary(t("Open")).icon(icon::FOLDER)).clicked() {
                let dir = openrazer_studio_core::paths::data_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            }
        });
    });
}

fn maintenance(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    widgets::group(ui, t("Report a problem"), |g| {
        g.row(t("Report"), t("Versions, devices and the daemon's log, in a text file you can read before sending"), |ui| {
            if ui.add(Button::secondary(t("Save a report…")).icon(icon::SAVE)).clicked() {
                let report = crate::report::build(snap);
                if let Some(path) = rfd::FileDialog::new().set_file_name("openrazer-report.txt").add_filter("Text", &["txt"]).save_file() {
                    match std::fs::write(&path, report) {
                        Ok(()) => app.toast(tf("Saved {}", &[&path.display()]), false),
                        Err(error) => app.toast(error.to_string(), true),
                    }
                }
            }
        });
        g.actions(|ui| {
            widgets::link_button(ui, t("Report a problem"), &format!("{REPOSITORY}/issues/new/choose"));
        });
    });
    let installed = app.installed.clone();
    widgets::group(ui, t("Repair"), |g| match &installed {
        Some(installed) => {
            g.value(t("Installed"), &tf("version {} in {}", &[&installed.version, &installed.dir.display()]));
            g.intro(t("Repair puts back any missing or damaged file, the Start menu entry and starting with Windows, and sets aside settings files that no longer read. Your profiles and macros are kept."));
            g.footer(t("Also in Windows Settings › Apps"), |ui| {
                if ui.add(Button::secondary(t("Repair Studio")).icon(icon::WRENCH)).clicked() {
                    run_setup(app, installed, "--repair");
                }
            });
        }
        None => {
            g.intro(t("This copy of Studio is not installed, so there is nothing to repair or remove: delete the folder it is in when you are done with it."));
            g.actions(|ui| {
                widgets::link_button(ui, t("Get the installer"), install::RELEASES);
            });
        }
    });
    danger(app, ui, installed.as_ref());
}

/// What cannot be undone: resetting Studio's own settings, and removing it.
fn danger(app: &mut App, ui: &mut egui::Ui, installed: Option<&install::Installed>) {
    widgets::danger_group(ui, t("Danger zone"), |g| {
        g.row(t("Reset Studio's settings"), t("The library of macros, app links and window settings. Devices, profiles and key bindings are kept by the daemon and stay."), |ui| {
            let confirm = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::unique("reset-confirm"))).unwrap_or(false);
            let text = if confirm { t("Click again to reset") } else { t("Reset…") };
            if ui.add(Button::danger(text).icon(icon::DELETE)).clicked() {
                if confirm {
                    app.settings = Default::default();
                    app.save_settings();
                    openrazer_studio_core::i18n::set(app.settings.language);
                    theme::install_fonts(ui.ctx());
                    app.toast(t("Studio's settings were reset"), false);
                }
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("reset-confirm"), !confirm));
            }
        });
        if let Some(installed) = installed {
            g.row(t("Uninstall Studio"), t("Removes Studio and the daemon. It is also in Windows Settings › Apps, and works there even when Studio itself will not start."), |ui| {
                if ui.add(Button::danger(t("Uninstall…")).icon(icon::DELETE)).clicked() {
                    run_setup(app, installed, "--uninstall");
                }
            });
        }
    });
}

/// Start the installed setup to repair or remove Studio, which closes this window.
fn run_setup(app: &mut App, installed: &install::Installed, action: &str) {
    match std::process::Command::new(installed.setup()).arg(action).spawn() {
        Ok(_) => {}
        Err(error) => app.toast(tf("Could not start {}: {}", &[&installed.setup().display(), &error]), true),
    }
}

fn experimental(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    let mut on = app.settings.osd;
    let (standing, state) = if on { (Standing::On, t("On")) } else { (Standing::Off, t("Off")) };
    let (flipped, ()) = widgets::switched_group(ui, t("DPI and profile on screen"), standing, state, Some(&mut on), |g| {
        g.intro(t("When a mouse's DPI button changes the DPI, a small hint at the bottom of the screen shows the new value for a moment; switching its onboard profile shows the profile's number."));
        g.note(t("The mouse has to report the change by itself, and not every model does. The profile hint can be up to two seconds late."));
        g.warning(t("Tried on the emulator only so far. Tell us in issue #60 whether it works with your mouse."));
        g.actions(|ui| {
            widgets::link_button(ui, t("Issue #60"), &format!("{REPOSITORY}/issues/60"));
        });
    });
    if flipped {
        app.settings.osd = on;
        app.save_settings();
    }
    let mut fast = app.settings.fast_charging;
    let (standing, state) = if fast { (Standing::On, t("On")) } else { (Standing::Off, t("Off")) };
    let (flipped, ()) = widgets::switched_group(ui, t("Show charging at once"), standing, state, Some(&mut fast), |g| {
        g.intro(t("Reads whether each device is charging every 2 seconds, rather than with its battery level every 30, so docking, plugging in or lifting a device shows within seconds."));
        g.note(t("Each read is one small report. A device that does not answer, such as a wireless one asleep, is asked every 30 seconds until it does."));
        g.warning(t("Not yet measured: whether being asked this often costs a wireless mouse battery, or keeps it from going to sleep. If your mouse stops sleeping or drains faster, switch it off."));
    });
    if flipped {
        app.settings.fast_charging = fast;
        crate::worker::set_fast_charging(fast);
        app.save_settings();
    }
    mouse_dock(app, ui, snap);
}

/// The Mouse Dock Pro as a mouse's receiver: the daemon's switch, kept by the daemon.
fn mouse_dock(app: &mut App, ui: &mut egui::Ui, snap: &Snapshot) {
    // A daemon from before the experiments has no switch to show.
    let Some(mut on) = snap.experimental["mouse_dock_pro"].as_bool() else { return };
    let (standing, state) = if on { (Standing::On, t("On")) } else { (Standing::Off, t("Off")) };
    let (flipped, ()) = widgets::switched_group(ui, t("Mouse Dock Pro as a receiver"), standing, state, Some(&mut on), |g| {
        g.intro(t("A mouse paired with a Mouse Dock Pro is listed on its own, its settings sent through the dock, with up to 8000 Hz on the models that take it. The dock's page gets a Paired mice tab to pair and unpair mice."));
        g.note(t("Ported from changes to OpenRazer that are not merged yet. Without the switch, the dock is only lit, as before."));
        g.warning(t("Tried on the emulator only so far: nobody has checked it on Windows with a real dock. If something goes wrong, switch it off."));
        g.actions(|ui| {
            for number in [3028, 2937, 2817] {
                widgets::link_button(ui, &format!("OpenRazer #{number}"), &format!("https://github.com/openrazer/openrazer/pull/{number}"));
            }
        });
    });
    if flipped {
        app.send(Command::Experimental { name: "mouse_dock_pro".into(), enabled: on });
    }
}

fn about(app: &mut App, ui: &mut egui::Ui) {
    widgets::group(ui, t("Links"), |g| {
        g.row(t("Source code"), "github.com/Ar4ikov/openrazer-win", |ui| {
            widgets::link_button(ui, "GitHub", REPOSITORY);
        });
        g.row(t("Community"), t("Questions, ideas, and your setups."), |ui| {
            widgets::link_button(ui, t("Discussions"), COMMUNITY);
        });
        g.row(t("Upstream"), t("The Linux driver this is a port of."), |ui| {
            widgets::link_button(ui, "OpenRazer", "https://openrazer.github.io/");
        });
        g.note(t("GPL-2.0-or-later. Not affiliated with Razer Inc. Product pictures are Razer's, shown from Razer's own site."));
        g.actions(|ui| {
            if ui.add(Button::secondary(t("Updates")).icon(icon::SYNC)).clicked() {
                app.page = Page::Updates;
            }
        });
    });
}
