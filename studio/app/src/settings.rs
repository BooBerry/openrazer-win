//! Studio's own settings: how the window behaves, the macro library, and
//! which profile each app switches to.  The daemon keeps everything about
//! the devices themselves.

use crate::layout::Variant;
use openrazer_studio_core::i18n::Lang;
use openrazer_studio_core::widgets::Look;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// "When `exe` is in front, `serial` shows `profile`."
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AppRule {
    pub exe: String,
    pub serial: String,
    pub profile: String,
}

/// A macro kept in the library, ready to put on any key.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LibraryMacro {
    pub name: String,
    /// A binding as the daemon stores it: `{"type": "keys", "events": [...]}`, etc.
    pub action: Value,
}

/// Where the window was, to open there again: its restored rectangle in
/// physical pixels, as Windows keeps it while the window is maximized,
/// minimized or in the tray, and whether it was maximized.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowPlace {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub maximized: bool,
}

/// The interface's theme, as chosen in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// The charcoal Studio has always had.
    #[default]
    Dark,
    Light,
    /// Whichever Windows has for apps, switching when it does: by hand, on
    /// Windows's own schedule, or through an app such as Auto Dark Mode.
    Auto,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Lang,
    /// Dark, light, or as Windows's own apps are.
    pub theme: Theme,
    /// Windows 11's Mica behind the page, in either theme.
    pub mica: bool,
    /// How pages are drawn: a list or cards. Both are offered while people
    /// vote on which to keep.
    pub look: Look,
    pub close_to_tray: bool,
    pub check_updates: bool,
    /// Which colour each device is, by serial, for those that cannot say.
    pub colours: BTreeMap<String, String>,
    /// A keyboard layout chosen by hand, by serial, over the one worked out.
    pub key_layouts: BTreeMap<String, Variant>,
    pub auto_switch: bool,
    pub app_rules: Vec<AppRule>,
    /// What each device goes back to when no app with a rule is in front.
    pub default_profiles: BTreeMap<String, String>,
    pub macros: Vec<LibraryMacro>,
    /// Brightness before "Lights off", by serial and zone, to put back.
    pub lights_before: BTreeMap<String, BTreeMap<String, f64>>,
    /// The effect before "Lights off" of zones with no brightness, only on
    /// and off (the DeathAdder 3.5G, issue #29), by serial and zone.
    pub effects_before: BTreeMap<String, BTreeMap<String, String>>,
    pub recent_colours: Vec<[u8; 3]>,
    /// Games given the stand-in for Razer's Chroma SDK DLL, by their program.
    pub chroma_games: Vec<String>,
    /// The name each device is given in Studio, by serial, where it isn't its
    /// own. The tray uses it too, unless the device has a tray name.
    pub device_names: BTreeMap<String, String>,
    /// The name each device has in the tray, by serial, where it isn't its own.
    pub tray_names: BTreeMap<String, String>,
    /// Devices left out of the tray, by serial.
    pub tray_hidden: BTreeSet<String>,
    /// Each device in the tray also has an icon of its own with its charge
    /// on it (issue #45).
    pub tray_battery_icons: bool,
    /// How those icons look.
    pub tray_icon_style: crate::trayart::Style,
    /// Their number as big as the icon allows: the tray's icons are 16
    /// pixels at 100% scaling, whatever the screen.
    pub tray_icon_large: bool,
    /// Their colour goes from red to green with the charge.
    pub tray_icon_by_level: bool,
    /// What they show at 100%.
    pub tray_icon_full: crate::trayart::Full,
    /// What the plate styles are drawn on.
    pub tray_icon_backdrop: crate::trayart::Backdrop,
    /// How the battery plate shows it is charging.
    pub tray_icon_charge_mark: crate::trayart::ChargeMark,
    /// The font of their number.
    pub tray_icon_font: crate::trayart::Font,
    /// The file of the font chosen as the custom one.
    pub tray_icon_custom_font: Option<String>,
    pub low_battery_warning: bool,
    /// The charge, in percent, the warning comes at.
    pub low_battery_warn_at: u8,
    /// The charge a device has to be charged past to be warned about again.
    pub low_battery_rearm_at: u8,
    /// Whether the warning is a window of Studio's, and for how many seconds.
    pub low_battery_popup: bool,
    pub low_battery_popup_seconds: u16,
    /// Whether it is a Windows notification, too or instead.
    pub low_battery_system_notification: bool,
    /// Show a mouse's DPI and profile changes on screen for a moment
    /// (issue #60). An experiment, so off unless switched on.
    pub osd: bool,
    /// Read devices' charging state every two seconds rather than with the
    /// battery level every thirty. An experiment, so off unless switched on.
    pub fast_charging: bool,
    /// Where the window was when last seen; none until it has been opened.
    pub window: Option<WindowPlace>,
    /// How wide the navigation column was dragged to; none for its own width.
    pub nav_width: Option<f32>,
    /// The order devices were dragged into, by the key the tray uses; empty
    /// for the daemon's order.
    pub device_order: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Lang::System,
            theme: Theme::default(),
            mica: false,
            look: Look::default(),
            close_to_tray: true,
            check_updates: true,
            colours: BTreeMap::new(),
            key_layouts: BTreeMap::new(),
            auto_switch: true,
            app_rules: Vec::new(),
            default_profiles: BTreeMap::new(),
            macros: Vec::new(),
            lights_before: BTreeMap::new(),
            effects_before: BTreeMap::new(),
            recent_colours: Vec::new(),
            chroma_games: Vec::new(),
            device_names: BTreeMap::new(),
            tray_names: BTreeMap::new(),
            tray_hidden: BTreeSet::new(),
            tray_battery_icons: false,
            tray_icon_style: crate::trayart::Style::default(),
            tray_icon_large: false,
            tray_icon_by_level: false,
            tray_icon_full: crate::trayart::Full::default(),
            tray_icon_backdrop: crate::trayart::Backdrop::default(),
            tray_icon_charge_mark: crate::trayart::ChargeMark::default(),
            tray_icon_font: crate::trayart::Font::default(),
            tray_icon_custom_font: None,
            low_battery_warning: true,
            low_battery_warn_at: 15,
            low_battery_rearm_at: 25,
            low_battery_popup: true,
            low_battery_popup_seconds: 10,
            low_battery_system_notification: false,
            osd: false,
            fast_charging: false,
            window: None,
            nav_width: None,
            device_order: Vec::new(),
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        openrazer_studio_core::paths::studio_dir().join("settings.json")
    }

    /// The saved settings; a file that will not read is set aside, not lost.
    pub fn load() -> Settings {
        let path = Self::path();
        let Ok(text) = std::fs::read_to_string(&path) else { return Settings::default() };
        match serde_json::from_str(&text) {
            Ok(settings) => settings,
            Err(_) => {
                let _ = std::fs::rename(&path, path.with_extension("json.unreadable"));
                Settings::default()
            }
        }
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = openrazer_studio_core::paths::write_atomic(&Self::path(), text.as_bytes());
        }
    }

    pub fn remember_colour(&mut self, colour: egui::Color32) {
        let rgb = [colour.r(), colour.g(), colour.b()];
        self.recent_colours.retain(|c| *c != rgb);
        self.recent_colours.insert(0, rgb);
        self.recent_colours.truncate(8);
    }

    /// The profile `serial` should show while `exe` is in front, if any.
    pub fn rule_for(&self, exe: &str, serial: &str) -> Option<&AppRule> {
        self.app_rules.iter().find(|r| r.exe.eq_ignore_ascii_case(exe) && r.serial == serial)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_or_partial_file_fills_in_the_rest() {
        let settings: Settings = serde_json::from_str(r#"{"close_to_tray": false, "language": "ru"}"#).unwrap();
        assert!(!settings.close_to_tray);
        assert_eq!(settings.language, Lang::Ru);
        assert!(settings.check_updates && settings.auto_switch);
        assert!(!settings.osd, "on-screen hints stay off until asked for");
        assert!(!Settings::default().osd);
        assert_eq!(settings.window, None, "a file from before the window was remembered opens it where it always opened");
    }

    #[test]
    fn the_window_place_survives_a_save() {
        let settings = Settings { window: Some(WindowPlace { left: -1600, top: 40, right: -200, bottom: 960, maximized: true }), ..Default::default() };
        let text = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.window, settings.window);
    }

    #[test]
    fn recent_colours_keep_the_newest_eight_once_each() {
        let mut settings = Settings::default();
        for i in 0..10u8 {
            settings.remember_colour(egui::Color32::from_rgb(i, 0, 0));
        }
        settings.remember_colour(egui::Color32::from_rgb(5, 0, 0));
        assert_eq!(settings.recent_colours.len(), 8);
        assert_eq!(settings.recent_colours[0], [5, 0, 0]);
        assert_eq!(settings.recent_colours.iter().filter(|c| **c == [5, 0, 0]).count(), 1);
    }
}
