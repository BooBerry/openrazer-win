//! The window: a navigation column on the left -- the app, Home, each
//! device, the tools, Settings and the daemon's state -- and the page beside it.

use super::device::Tab;
use super::edit::{DeviceEdit, Pending};
use crate::appwatch::Rules;
use crate::images::Images;
use crate::settings::Settings;
use crate::shell::{self, Tray, TrayAction};
use crate::updates::{Phase, Status, Updater};
use crate::worker::{self, Command, DaemonState, Device, Shared, Snapshot};
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind};
use openrazer_studio_core::theme::{self, icon};
use openrazer_studio_core::{install, t, tf, widgets};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The tray icon, kept here so Quit can take it down before the process
/// exits rather than leave a ghost in the tray. Quit does not always come on
/// the UI thread: the installer's signal arrives on a thread of its own.
static TRAY: Mutex<Option<TrayIcon>> = Mutex::new(None);

struct TrayIcon(Tray);

// It is not `Send` for an `Rc` inside it, but it is only ever put here on the
// UI thread and then dropped, once, by whichever thread ends the process; and
// removing an icon from the tray is a call to the shell that any thread can make.
unsafe impl Send for TrayIcon {}

/// The width of the navigation column, until it is dragged wider or narrower.
const NAV_WIDTH: f32 = 224.0;
/// How far it can be dragged: narrower cuts the page names, wider than this
/// takes more from the page than a long device name needs.
const NAV_WIDTHS: std::ops::RangeInclusive<f32> = 200.0..=480.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    /// One device, the one in `App::selected`.
    Device,
    Macros,
    Integrations,
    Updates,
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Home => t("Home"),
            Page::Device => t("Devices"),
            Page::Macros => t("Macros"),
            Page::Integrations => t("Integrations"),
            Page::Updates => t("Updates"),
            Page::Settings => t("Settings"),
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Page::Home => icon::HOME,
            Page::Device => icon::DEVICES,
            Page::Macros => icon::MACROS,
            Page::Integrations => icon::INTEGRATIONS,
            Page::Updates => icon::SYNC,
            Page::Settings => icon::SETTINGS,
        }
    }
}

pub struct App {
    pub shared: Shared,
    pub tx: Sender<Command>,
    pub images: Images,
    pub page: Page,
    /// The device the device page shows.
    pub selected: Option<String>,
    pub edits: HashMap<String, DeviceEdit>,
    pending: Vec<Pending>,
    pub settings: Settings,
    /// A copy for the thread that switches profiles by app.
    rules: Rules,
    serials: Arc<Mutex<Vec<String>>>,
    pub autostart: bool,
    pub device_ui: super::device::DeviceUi,
    pub lighting: super::lighting::LightingUi,
    pub macros: super::macros::MacrosUi,
    /// Which section of Settings is open.
    pub settings_ui: super::settings::SettingsUi,
    /// The integration whose page is open, and what the catalogue is searched for.
    pub integrations_ui: super::integrations::IntegrationsUi,
    pub arts: super::canvas::Arts,
    pub updates: Updater,
    pub notes: super::updates::NotesCache,
    pub installed: Option<install::Installed>,
    pub started: Instant,
    tray_ok: bool,
    /// What the tray says of the devices now.
    tray_lines: Vec<String>,
    /// The batteries shown as icons of their own, as last sent to the tray.
    tray_batteries: Vec<shell::BatteryIcon>,
    /// The taskbar the battery icons were last drawn for.
    tray_look: Option<shell::IconLook>,
    /// Whether the window was opened see-through, for Mica.
    see_through: bool,
    /// The theme the interface and the window were last put in: light, Mica.
    ui_theme: Option<(bool, bool)>,
    low_battery: super::battery::LowBattery,
    capture: Option<Capture>,
    /// The library macro the screenshot hook opened, so it is opened once.
    macros_opened: Option<usize>,
    /// eframe shows the window after its first frame whatever the viewport
    /// asked for, so a background start hides it again for a few frames.
    hide_frames: u8,
    /// Remembering where the window is, between runs.
    place: WindowMemory,
}

/// The window opens where it was left, at the size it had, maximized if it
/// was; and where it is now is saved whenever that changes.
struct WindowMemory {
    /// Off for a screenshot run, or one given a size to check the design at.
    on: bool,
    /// Maximizing is asked of egui on the first frame, so it knows of it.
    maximize: bool,
    /// When the window's place was last looked at: not every frame.
    checked: Instant,
}

impl WindowMemory {
    fn start(settings: &Settings) -> WindowMemory {
        let on = std::env::var_os("OPENRAZER_STUDIO_CAPTURE").is_none() && std::env::var_os("OPENRAZER_STUDIO_SIZE").is_none();
        let saved = settings.window.filter(|_| on);
        if let Some(saved) = &saved {
            shell::restore_placement(saved);
        }
        WindowMemory { on, maximize: saved.is_some_and(|s| s.maximized), checked: Instant::now() }
    }
}

/// For checking the design: `OPENRAZER_STUDIO_CAPTURE=path.png` saves one
/// screenshot of the window once the daemon has answered, then exits.
/// `OPENRAZER_STUDIO_PAGE` picks the page: `home`, `devices:0:performance`,
/// `lighting:0:studio`, `macros` (`macros:0` with the first library macro
/// open), `integrations` (`integrations:chroma` with that integration's page
/// open), `settings` (`settings:daemon` on that section), `updates` (`updates:downloading`,
/// `updates:ready`, `updates:installing` or `updates:failed` as if that were
/// happening, over the releases kept in `updates.json`).
/// `OPENRAZER_STUDIO_SCROLL` scrolls the page down that many points first.
/// `OPENRAZER_STUDIO_OSD=1600` (or `profile:2`) also shows that on-screen hint,
/// with a copy at the bottom of the window for the capture to see.
struct Capture {
    path: std::path::PathBuf,
    page: String,
    started: Instant,
    requested: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, background: bool, see_through: bool) -> App {
        let settings = Settings::load();
        openrazer_studio_core::i18n::set(settings.language);
        crate::worker::set_fast_charging(settings.fast_charging);
        let (light, mica) = chosen_theme(&settings, see_through);
        theme::set(light, mica);
        theme::apply(&cc.egui_ctx);
        #[cfg(debug_assertions)]
        if std::env::var_os("OPENRAZER_STUDIO_DEBUG").is_some() {
            cc.egui_ctx.global_style_mut(|s| {
                s.debug.show_expand_width = true;
                s.debug.show_expand_height = false;
            });
        }
        let shared: Shared = Default::default();
        let ctx = cc.egui_ctx.clone();
        let tx = worker::spawn(shared.clone(), move || ctx.request_repaint());
        // A run that only takes a screenshot is not what should start at sign-in.
        if std::env::var_os("OPENRAZER_STUDIO_CAPTURE").is_none() {
            crate::daemon::refresh_autostart();
        }
        openrazer_studio_core::process::listen_for_quit(quit);

        let ctx = cc.egui_ctx.clone();
        let tray_tx = tx.clone();
        let tray = Tray::new(move |action| match action {
            TrayAction::Open => {
                shell::show();
                ctx.request_repaint();
            }
            TrayAction::Toggle => {
                shell::toggle();
                ctx.request_repaint();
            }
            TrayAction::RestartDaemon => {
                let _ = tray_tx.send(Command::RestartDaemon);
            }
            TrayAction::Quit => quit(),
        });
        let tray_ok = tray.is_some();
        *TRAY.lock().unwrap() = tray.map(TrayIcon);
        if background && !tray_ok {
            // Nowhere to live but the window, so show it after all.
            shell::show();
        }

        let rules: Rules = Arc::new(Mutex::new(settings.clone()));
        let serials = Arc::new(Mutex::new(Vec::new()));
        crate::appwatch::spawn(rules.clone(), tx.clone(), serials.clone());
        let capture = std::env::var_os("OPENRAZER_STUDIO_CAPTURE").map(|path| Capture {
            path: path.into(),
            page: std::env::var("OPENRAZER_STUDIO_PAGE").unwrap_or_default(),
            started: Instant::now(),
            requested: false,
        });
        let updates = Updater::start(cc.egui_ctx.clone(), settings.check_updates && capture.is_none());
        let place = WindowMemory::start(&settings);

        App {
            see_through,
            ui_theme: None,
            shared,
            tx,
            images: Images::default(),
            page: Page::Home,
            selected: None,
            edits: HashMap::new(),
            pending: Vec::new(),
            settings,
            rules,
            serials,
            autostart: crate::daemon::autostart_enabled(),
            device_ui: Default::default(),
            lighting: Default::default(),
            macros: Default::default(),
            arts: Default::default(),
            updates,
            notes: Default::default(),
            installed: install::installed(),
            started: Instant::now(),
            tray_ok,
            tray_lines: Vec::new(),
            tray_batteries: Vec::new(),
            tray_look: None,
            low_battery: Default::default(),
            hide_frames: if background && tray_ok { 4 } else { 0 },
            place,
            capture,
            macros_opened: None,
            settings_ui: Default::default(),
            integrations_ui: Default::default(),
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
    }

    pub fn toast(&self, text: impl Into<String>, error: bool) {
        self.shared.lock().unwrap().toast = Some(worker::Toast { text: text.into(), error, at: Instant::now() });
    }

    /// Save the settings, and hand the app-switching thread its copy.
    /// Keep the navigation column's width once a drag of its edge has ended:
    /// one write, not one a frame.
    fn remember_nav_width(&mut self, ctx: &egui::Context, width: f32) {
        if self.capture.is_some() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let width = width.round();
        if (width - self.settings.nav_width.unwrap_or(NAV_WIDTH)).abs() >= 1.0 {
            self.settings.nav_width = Some(width);
            self.save_settings();
        }
    }

    /// Keep the order after the device at `from` in the list as shown is
    /// dropped before the one at `to`.
    pub fn move_device(&mut self, snap: &Snapshot, from: usize, to: usize) {
        let listed: Vec<String> = snap.devices.iter().map(|d| super::battery::key(snap, d)).collect();
        let order = super::order::moved(&self.settings.device_order, &listed, from, to);
        if order != self.settings.device_order {
            self.settings.device_order = order;
            self.save_settings();
        }
    }

    pub fn save_settings(&mut self) {
        self.settings.save();
        *self.rules.lock().unwrap() = self.settings.clone();
        self.updates.set_enabled(self.settings.check_updates);
    }

    /// Maximize the window on its first frame if it was left maximized, and
    /// save where it is when that has changed. Looked at once a second at
    /// most, and once more a second after any frame, so the end of a drag is
    /// caught though nothing else asks for a frame.
    fn remember_place(&mut self, ctx: &egui::Context) {
        if !self.place.on {
            return;
        }
        // While a background start parks the window it is not where it will be.
        if self.hide_frames > 0 {
            return;
        }
        if std::mem::take(&mut self.place.maximize) {
            // Parked in the tray, the window comes back maximized when opened;
            // asking egui would show it now.
            if !shell::restore_to_maximized() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            }
            return;
        }
        let closing = ctx.input(|i| i.viewport().close_requested());
        let since = self.place.checked.elapsed();
        if !closing && since < Duration::from_secs(1) {
            // A frame comes with a move or a resize, but none may follow the last.
            ctx.request_repaint_after(Duration::from_secs(1) - since);
            return;
        }
        self.place.checked = Instant::now();
        let Some(now) = shell::placement() else { return };
        if self.settings.window != Some(now) {
            self.settings.window = Some(now);
            self.save_settings();
        }
    }

    /// Seconds since the window opened, for animations.
    pub fn time(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    pub fn device<'a>(&self, snap: &'a Snapshot) -> Option<&'a Device> {
        let serial = self.selected.as_ref()?;
        snap.devices.iter().find(|d| &d.serial == serial)
    }

    /// Open the page of the device `serial`, on `tab` if given.
    pub fn open_device(&mut self, serial: &str, tab: Option<Tab>) {
        self.page = Page::Device;
        if let Some(tab) = tab {
            self.device_ui.tab = tab;
        }
        if self.selected.as_deref() != Some(serial) {
            self.selected = Some(serial.to_string());
            // Re-read what may have changed on the device itself.
            self.send(Command::LoadDevice(serial.to_string()));
        }
    }

    /// Run whatever was waiting for the user to stop dragging.
    fn flush_pending(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending).into_iter().partition(|p| p.due <= now);
        self.pending = waiting;
        for pending in due {
            self.send(pending.command);
        }
        if let Some(next) = self.pending.iter().map(|p| p.due).min() {
            ctx.request_repaint_after(next.saturating_duration_since(now));
        }
    }

    /// Queue `command`, replacing an earlier one of the same kind.
    pub fn debounce(&mut self, key: String, command: Command, delay_ms: u64) {
        self.pending.retain(|p| p.key != key);
        self.pending.push(Pending { key, command, due: Instant::now() + Duration::from_millis(delay_ms) });
    }

    /// Whether a command queued under `key` is still waiting to go.
    /// Send at once what is waiting to go to `serial`. Before it switches
    /// profile, so that an edit lands in the profile it was made in, not in
    /// the next one (issue #19).
    pub fn flush_device(&mut self, serial: &str) {
        let (now, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending).into_iter().partition(|p| p.key.contains(serial));
        self.pending = waiting;
        for pending in now {
            self.send(pending.command);
        }
    }

    pub fn is_pending(&self, key: &str) -> bool {
        self.pending.iter().any(|p| p.key == key)
    }

    /// The picture of `device`: of the colour its owner said it is, if it comes in several.
    pub fn picture(&self, device: &Device) -> Option<String> {
        let chosen = self.settings.colours.get(&device.serial);
        device.images.iter().find(|(colour, _)| Some(colour) == chosen).map(|(_, url)| url.clone()).or_else(|| device.image.clone())
    }
}

/// Show `lines` in the tray, if there is one.
fn set_tray_devices(lines: &[String]) {
    if let Some(TrayIcon(tray)) = TRAY.lock().unwrap().as_mut() {
        tray.set_devices(lines);
    }
}

/// Show `batteries` as icons of their own in the tray, if there is one.
fn set_tray_batteries(batteries: &[shell::BatteryIcon], look: shell::IconLook) {
    if let Some(TrayIcon(tray)) = TRAY.lock().unwrap().as_mut() {
        tray.set_batteries(batteries, look);
    }
}

fn quit() {
    drop(TRAY.lock().unwrap().take());
    std::process::exit(0);
}

impl App {
    /// Whether the window has Mica now: chosen when it opened.
    pub fn mica_now(&self) -> bool {
        self.see_through
    }
}

/// The theme to draw in: light or not, and Mica or not.  For screenshots,
/// `OPENRAZER_STUDIO_THEME=light` (or `dark`) wins over the settings.
fn chosen_theme(settings: &Settings, see_through: bool) -> (bool, bool) {
    use crate::settings::Theme;
    let light = match std::env::var("OPENRAZER_STUDIO_THEME").as_deref() {
        Ok("light") => true,
        Ok("dark") => false,
        _ => match settings.theme {
            Theme::Dark => false,
            Theme::Light => true,
            Theme::Auto => !crate::taskbar::look().apps_dark,
        },
    };
    (light, settings.mica && see_through)
}

impl eframe::App for App {
    /// See-through under Mica, so the backdrop shows where the page does not
    /// paint; the page's own colour otherwise.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if theme::mica() { [0.0; 4] } else { theme::base().to_normalized_gamma_f32() }
    }

    /// eframe 0.38 runs no pass while the window is hidden, only this. Studio
    /// asks for one all the same: in the tray it still draws the battery
    /// icons, follows Windows's theme, and shows the low-battery and DPI
    /// popups, which are windows of their own. (A minimized window draws
    /// nothing past that: see `ui`.)
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        widgets::set_look(self.settings.look);
        // The theme: looked at every frame, which comes every two seconds or
        // so even in the tray, so that Auto follows Windows within seconds.
        let wanted = chosen_theme(&self.settings, self.see_through);
        if self.ui_theme != Some(wanted) {
            theme::set(wanted.0, wanted.1);
            theme::restyle(ctx);
            if shell::window_theme(!wanted.0, wanted.1) {
                self.ui_theme = Some(wanted);
            }
            ctx.request_repaint();
        }
        if self.hide_frames > 0 {
            self.hide_frames -= 1;
            shell::hide();
            ctx.request_repaint();
        }
        self.remember_place(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.settings.close_to_tray && self.tray_ok && self.capture.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            shell::hide();
        }
        let mut snap = self.shared.lock().unwrap().clone();
        snap.names = self.settings.device_names.clone();
        // A screenshot shows the daemon's order, the same on every machine.
        if self.capture.is_none() {
            super::order::sort(&mut snap, &self.settings.device_order);
        }
        if egui::DragAndDrop::has_payload_of_type::<super::order::Dragged>(ctx) {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        self.sync(&snap);
        self.flush_pending(ctx);
        // Worked out in the tray too, where they are read and warned about.
        let lines = super::battery::tray_lines(&self.settings, &snap);
        if lines != self.tray_lines {
            set_tray_devices(&lines);
            self.tray_lines = lines;
        }
        // Drawn for the taskbar: when Windows switches between light and dark
        // (by hand, on a schedule, or by an app such as Auto Dark Mode, which
        // all write the same setting), every icon is drawn again. Looked at
        // on every frame, which comes every two seconds or so even in the
        // tray, when the worker has polled the daemon.
        let batteries = super::battery::tray_icons(&self.settings, &snap);
        let look = shell::IconLook::chosen(&self.settings);
        if batteries != self.tray_batteries || Some(look) != self.tray_look {
            set_tray_batteries(&batteries, look);
            self.tray_batteries = batteries;
            self.tray_look = Some(look);
        }
        self.low_battery.check(&self.settings, &snap);
        self.low_battery.show(ctx, &self.settings);
        super::osd::show(ctx, &self.settings, &snap); // On-screen DPI and profile hints (issue #60).
        // In the tray (or minimized) nothing is seen, so draw nothing: a page
        // that animates would otherwise keep asking for frames (issue #28).
        // Restoring the window brings a frame of its own.
        if self.hide_frames == 0 && self.capture.is_none() && ctx.input(|i| i.viewport().minimized == Some(true)) {
            return;
        }
        if let Some(version) = self.updates.just_updated() {
            self.toast(tf("Updated to {}", &[&version]), false);
        }

        // The column's edge can be dragged, so long device names fit; its
        // width is kept, but not for a screenshot, which is always the same.
        let saved = self.settings.nav_width.filter(|_| self.capture.is_none()).unwrap_or(NAV_WIDTH);
        let nav = egui::Panel::left("nav")
            .default_size(saved.clamp(*NAV_WIDTHS.start(), *NAV_WIDTHS.end()))
            .size_range(NAV_WIDTHS)
            .resizable(self.capture.is_none())
            .show_separator_line(true)
            .frame(Frame::new().fill(theme::nav()).inner_margin(Margin { left: 12, right: 12, top: 18, bottom: 14 }))
            .show(root, |ui| self.nav(ui, &snap));
        self.remember_nav_width(ctx, nav.response.rect.width());
        egui::CentralPanel::default().frame(Frame::new().fill(theme::bg()).inner_margin(Margin { left: 32, right: 28, top: 20, bottom: 0 })).show(root, |ui| {
            ui.set_max_width(ui.available_width().min(1480.0));
            self.page(ui, &snap)
        });

        self.toast_area(ctx, &snap);
        self.capture(ctx, &snap);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        drop(TRAY.lock().unwrap().take());
    }
}

impl App {
    /// Keep the selection pointing at something that exists, and edits current.
    fn sync(&mut self, snap: &Snapshot) {
        if self.selected.as_ref().is_none_or(|s| !snap.devices.iter().any(|d| &d.serial == s)) {
            self.selected = snap.devices.first().map(|d| d.serial.clone());
        }
        for device in &snap.devices {
            let detail = snap.details.get(&device.serial);
            let edit = self.edits.entry(device.serial.clone()).or_default();
            if let Some(detail) = detail {
                edit.refresh(device, detail, snap);
            }
        }
        *self.serials.lock().unwrap() = snap.devices.iter().map(|d| d.serial.clone()).collect();
    }

    // -- the navigation column ------------------------------------------------------------
    fn nav(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        ui.spacing_mut().item_spacing.y = 2.0;
        // Who we are.
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            theme::logo(ui.painter(), rect.center(), 30.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("OpenRazer").font(theme::bold(15.5)).color(theme::text()));
                ui.label(RichText::new("STUDIO").font(theme::bold(10.0)).color(theme::accent()).extra_letter_spacing(2.6));
            });
        });
        ui.add_space(20.0);
        if nav_item(ui, Page::Home.glyph(), Page::Home.title(), self.page == Page::Home) {
            self.page = Page::Home;
        }

        // The devices, one item each.
        ui.add_space(14.0);
        nav_section(ui, t("Devices"), &snap.devices.len().to_string());
        // What the bottom of the column needs; the devices scroll in the rest.
        let tools = 2.0 * 42.0 + 40.0;
        let bottom = 2.0 * 42.0 + 56.0 + if snap.synapse.is_empty() { 0.0 } else { 20.0 };
        let room = (ui.available_height() - tools - bottom - 24.0).max(52.0);
        let mut dropped = None;
        egui::ScrollArea::vertical().id_salt("nav-devices").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if snap.devices.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(widgets::faint(match snap.daemon {
                        DaemonState::Running(_) if !super::home::still_starting(snap) => t("None found"),
                        _ => "—",
                    }));
                });
            }
            for (index, device) in snap.devices.iter().enumerate() {
                let selected = self.page == Page::Device && self.selected.as_deref() == Some(device.serial.as_str());
                let response = self.nav_device(ui, device, snap, selected);
                if response.clicked() {
                    self.open_device(&device.serial.clone(), None);
                }
                // Dragged up or down the list to another place.
                if response.drag_started() {
                    response.dnd_set_drag_payload(super::order::Dragged(index));
                }
                let after = ui.ctx().pointer_interact_pos().is_some_and(|p| p.y > response.rect.center().y);
                if response.dnd_hover_payload::<super::order::Dragged>().is_some() {
                    let y = if after { response.rect.bottom() + 1.0 } else { response.rect.top() - 1.0 };
                    ui.painter().hline(response.rect.x_range(), y, Stroke::new(2.0_f32, theme::accent()));
                }
                if let Some(dragged) = response.dnd_release_payload::<super::order::Dragged>() {
                    dropped = Some((dragged.0, index + usize::from(after)));
                }
            }
        });
        if let Some((from, to)) = dropped {
            self.move_device(snap, from, to);
        }

        ui.add_space(14.0);
        nav_section(ui, t("Tools"), "");
        for page in [Page::Macros, Page::Integrations] {
            if nav_item(ui, page.glyph(), page.title(), self.page == page) {
                self.page = page;
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            self.daemon_status(ui, snap);
            ui.add_space(8.0);
            if nav_item(ui, Page::Settings.glyph(), Page::Settings.title(), self.page == Page::Settings) {
                self.page = Page::Settings;
            }
            let status = self.updates.status();
            if nav_updates(ui, self.page == Page::Updates, &status) {
                self.page = Page::Updates;
            }
        });
    }

    fn nav_device(&mut self, ui: &mut egui::Ui, device: &Device, snap: &Snapshot, selected: bool) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click_and_drag());
        paint_nav_item(ui, rect, selected, response.hovered());
        let thumb = Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 15.0), vec2(38.0, 30.0));
        draw_picture(self, ui, device, thumb);
        let painter = ui.painter_at(rect);
        let x = thumb.right() + 10.0;
        let width = rect.right() - x - 8.0;
        let name = widgets::galley_fit(ui, &title(device, snap), theme::body(13.5), theme::text(), width);
        painter.galley(pos2(x, rect.center().y - name.size().y + 1.0), name, if selected || response.hovered() { theme::text() } else { theme::text_dim() });
        let detail = snap.details.get(&device.serial);
        let mut line = kind_label(&device.kind).to_string();
        if let Some(level) = detail.and_then(|d| d.battery) {
            line = format!("{line} · {level:.0}%");
        }
        let sub = widgets::galley_fit(ui, &line, theme::body(11.5), theme::text_faint(), width);
        painter.galley(pos2(x, rect.center().y + 1.0), sub, theme::text_faint());
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&device.name)
    }

    fn daemon_status(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let (colour, text) = match &snap.daemon {
            DaemonState::Running(info) if info["state"] == "starting" => (theme::warn(), t("Daemon starting…").to_string()),
            DaemonState::Running(info) => (theme::accent(), tf("Daemon {}", &[&info["version"].as_str().unwrap_or("?")])),
            DaemonState::Connecting => (theme::text_faint(), t("Connecting…").to_string()),
            DaemonState::NotRunning(_) => (theme::danger(), t("Daemon not running").to_string()),
        };
        let width = ui.available_width();
        ui.allocate_ui_with_layout(vec2(width, 52.0), Layout::top_down(Align::Min), |ui| {
            ui.set_min_size(vec2(width, 52.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                widgets::status_dot(ui, colour, &text);
                if snap.busy {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(8.0);
                        ui.add(egui::Spinner::new().size(12.0).color(theme::text_faint()));
                    });
                }
            });
            if !snap.synapse.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    widgets::status_dot(ui, theme::warn(), t("Razer Synapse is running"));
                });
            }
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(RichText::new(format!("Studio {}", env!("CARGO_PKG_VERSION"))).size(11.5).color(theme::text_faint()));
            });
        });
        ui.add_space(4.0);
        let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0_f32, theme::border()));
    }

    // -- the page -----------------------------------------------------------------------
    fn page(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let needs_daemon = matches!(self.page, Page::Home | Page::Device | Page::Macros);
        if needs_daemon {
            match &snap.daemon {
                DaemonState::Connecting => {
                    widgets::page_header(ui, self.page.title(), "", |_| {});
                    widgets::empty_state(ui, t("Connecting to the daemon…"), "", |ui| {
                        ui.add(egui::Spinner::new().size(18.0).color(theme::accent()));
                    });
                    return;
                }
                DaemonState::NotRunning(reason) => {
                    let reason = reason.clone();
                    super::setup::page(self, ui, snap, &reason);
                    return;
                }
                DaemonState::Running(_) => {}
            }
        }
        match self.page {
            Page::Home => super::home::page(self, ui, snap),
            Page::Device => super::device::page(self, ui, snap),
            Page::Macros => super::macros::page(self, ui, snap),
            Page::Integrations => super::integrations::page(self, ui, snap),
            Page::Updates => super::updates::page(self, ui),
            Page::Settings => super::settings::page(self, ui, snap),
        }
    }

    fn toast_area(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        let Some(toast) = &snap.toast else { return };
        let age = toast.at.elapsed().as_secs_f32();
        let life = if toast.error { 7.0 } else { 3.5 };
        if age > life {
            return;
        }
        let fade = ((life - age) / 0.4).clamp(0.0, 1.0);
        let colour = if toast.error { theme::danger() } else { theme::accent() };
        egui::Area::new(egui::Id::unique("toast")).anchor(Align2::RIGHT_BOTTOM, vec2(-24.0, -24.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            let response = Frame::new()
                .fill(theme::surface_hi().gamma_multiply(fade))
                .stroke(Stroke::new(1.0_f32, theme::border_hi().gamma_multiply(fade)))
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .shadow(theme::shadow())
                .inner_margin(Margin { left: 18, right: 16, top: 12, bottom: 12 })
                .show(ui, |ui| {
                    ui.set_max_width(420.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let glyph = if toast.error { icon::WARNING } else { icon::CHECK };
                        widgets::icon(ui, glyph, 14.0, colour.gamma_multiply(fade));
                        ui.add(egui::Label::new(RichText::new(&toast.text).color(theme::text().gamma_multiply(fade))).wrap());
                    });
                })
                .response;
            let bar = Rect::from_min_size(response.rect.min + vec2(0.0, 8.0), vec2(3.0, response.rect.height() - 16.0));
            ui.painter().rect_filled(bar, CornerRadius::same(2), colour.gamma_multiply(fade));
        });
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn capture(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        let Some(capture) = self.capture.as_ref() else { return };
        let (spec, started, requested, path) = (capture.page.clone(), capture.started, capture.requested, capture.path.clone());
        let settled = match &snap.daemon {
            DaemonState::Running(info) => !snap.devices.is_empty() || info["state"] == "ready",
            _ => snap.start_error.is_some(),
        };
        let ready = settled && !snap.busy && started.elapsed() > Duration::from_secs(6);
        if !requested {
            let parts: Vec<&str> = spec.split(':').collect();
            let page = match parts.first().copied().unwrap_or("home") {
                "devices" | "lighting" => Page::Device,
                "macros" => Page::Macros,
                "integrations" => Page::Integrations,
                "updates" => Page::Updates,
                "settings" => Page::Settings,
                _ => Page::Home,
            };
            self.page = page;
            if let (Page::Updates, Some(state)) = (page, parts.get(1)) {
                self.updates.pretend(state);
            }
            if let (Page::Settings, Some(section)) = (page, parts.get(1)) {
                self.settings_ui.open(section);
            }
            if let (Page::Integrations, Some(which)) = (page, parts.get(1)) {
                self.integrations_ui.open(which);
            }
            if let Some(device) = parts.get(1).and_then(|i| i.parse::<usize>().ok()).and_then(|i| snap.devices.get(i)) {
                self.selected = Some(device.serial.clone());
            }
            if let (Page::Macros, Some(index)) = (page, parts.get(1).and_then(|i| i.parse::<usize>().ok())) {
                if self.macros_opened.is_none() {
                    super::macros::open(self, index);
                    self.macros_opened = Some(index);
                }
            }
            if parts.first() == Some(&"lighting") {
                self.device_ui.tab = Tab::Lighting;
                self.lighting.studio = parts.get(2) == Some(&"studio");
            } else if let (Page::Device, Some(sub)) = (page, parts.get(2)) {
                self.device_ui.tab = Tab::from_name(sub);
            }
            if ready {
                if let Some(capture) = self.capture.as_mut() {
                    capture.requested = true;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                    let [w, h] = image.resolution();
                    let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
                    if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                        let _ = buffer.save(&path);
                    }
                    quit();
                })));
            }
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        ctx.request_repaint();
    }
}

/// The fill and green edge of a navigation item.
fn paint_nav_item(ui: &egui::Ui, rect: Rect, selected: bool, hovered: bool) {
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(theme::RADIUS_SM), theme::surface_hi());
        painter.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)), CornerRadius::same(2), theme::accent());
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::same(theme::RADIUS_SM), theme::surface());
    }
}

/// An icon and a name in the navigation column. True when clicked.
fn nav_item(ui: &mut egui::Ui, glyph: &str, label: &str, selected: bool) -> bool {
    nav_row(ui, glyph, label, selected).clicked()
}

/// *Updates* in the navigation column: the same row whatever is going on,
/// with a quiet mark at its right end when there is something to see.
fn nav_updates(ui: &mut egui::Ui, selected: bool, status: &Status) -> bool {
    let response = nav_row(ui, Page::Updates.glyph(), Page::Updates.title(), selected);
    let rect = response.rect;
    let right = pos2(rect.right() - 12.0, rect.center().y);
    let painter = ui.painter();
    match &status.phase {
        Phase::Downloading(progress) => {
            let fraction = if progress.total > 0 { (progress.done as f32 / progress.total as f32).clamp(0.0, 1.0) } else { 0.0 };
            painter.text(right, Align2::RIGHT_CENTER, format!("{:.0}%", fraction * 100.0), theme::bold(11.5), theme::accent());
            let track = Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 4.0), pos2(rect.right() - 12.0, rect.bottom() - 2.0));
            painter.rect_filled(track, CornerRadius::same(1), theme::border());
            painter.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * fraction, track.height())), CornerRadius::same(1), theme::accent());
        }
        Phase::Ready => {
            painter.text(right, Align2::RIGHT_CENTER, icon::CHECK, theme::icon_font(12.0), theme::accent());
        }
        _ => {
            if let Some(release) = status.newest().filter(|_| status.worth_a_mention()) {
                let version = painter.layout_no_wrap(release.version.clone(), theme::bold(11.5), theme::accent());
                painter.circle_filled(pos2(right.x - version.size().x - 8.0, right.y), 3.0, theme::accent());
                painter.galley(pos2(right.x - version.size().x, right.y - version.size().y / 2.0), version, theme::accent());
            }
        }
    }
    match status.newest().filter(|_| status.worth_a_mention()) {
        Some(release) => response.on_hover_text(tf("Version {} is out", &[&release.version])).clicked(),
        None => response.clicked(),
    }
}

/// The row of an icon and a name.
fn nav_row(ui: &mut egui::Ui, glyph: &str, label: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let hovered = response.hovered();
    paint_nav_item(ui, rect, selected, hovered);
    let painter = ui.painter();
    painter.text(pos2(rect.left() + 22.0, rect.center().y), Align2::CENTER_CENTER, glyph, theme::icon_font(16.0), if selected { theme::accent() } else if hovered { theme::text() } else { theme::text_dim() });
    let text = widgets::galley_fit(ui, label, theme::body(14.0), theme::text(), rect.width() - 52.0);
    painter.galley_with_override_text_color(pos2(rect.left() + 44.0, rect.center().y - text.size().y / 2.0), text, if selected || hovered { theme::text() } else { theme::text_dim() });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small heading in the navigation column, with a count on the right.
fn nav_section(ui: &mut egui::Ui, title: &str, count: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let text = widgets::galley(ui, &title.to_uppercase(), theme::bold(10.5), theme::text_faint(), 1.4);
    ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - text.size().y / 2.0), text, theme::text_faint());
    if !count.is_empty() {
        ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, count, theme::bold(10.5), theme::text_faint());
    }
}

/// "Razer BlackWidow V3" → "BlackWidow V3": every name starts with Razer.
pub fn short_name(name: &str) -> String {
    name.strip_prefix("Razer ").unwrap_or(name).to_string()
}

/// The name to show for `device`: short, and with the end of its serial when
/// another device here has the same name -- two headsets of one model would
/// otherwise look like one device listed twice.
pub fn title(device: &Device, snap: &Snapshot) -> String {
    // A name of its own is the one to go by, and tells it apart already.
    if let Some(given) = given_name(snap, &super::battery::key(snap, device)) {
        return given.to_string();
    }
    let name = short_name(&device.name);
    if snap.devices.iter().filter(|d| d.name == device.name).count() < 2 {
        return name;
    }
    let tail: Vec<char> = device.serial.chars().rev().take(4).collect();
    format!("{name} · {}", tail.into_iter().rev().collect::<String>())
}

/// The name the device filed under `key` was given in Studio, if any.
pub fn given_name<'a>(snap: &'a Snapshot, key: &str) -> Option<&'a str> {
    snap.names.get(key).map(|name| name.trim()).filter(|name| !name.is_empty())
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "keyboard" => t("Keyboard"),
        "mouse" => t("Mouse"),
        "headset" => t("Headset"),
        "mousemat" => t("Mousepad"),
        "keypad" => t("Keypad"),
        "core" => t("eGPU enclosure"),
        "accessory" => t("Accessory"),
        _ => t("Device"),
    }
}

pub fn fit(size: egui::Vec2, bounds: egui::Vec2) -> egui::Vec2 {
    let scale = (bounds.x / size.x).min(bounds.y / size.y);
    size * scale
}

/// A scrolling page body, with room at the bottom.
///
/// `OPENRAZER_STUDIO_SCROLL=px`, with a capture, starts it scrolled that far
/// down: a window is no taller than the screen, and a long page goes on below.
pub fn scroll(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let mut area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
    if std::env::var_os("OPENRAZER_STUDIO_CAPTURE").is_some() {
        if let Some(offset) = std::env::var("OPENRAZER_STUDIO_SCROLL").ok().and_then(|s| s.parse::<f32>().ok()) {
            area = area.vertical_scroll_offset(offset);
        }
    }
    area.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = theme::GAP;
        add(ui);
        ui.add_space(12.0);
    });
}

/// A device picture, fitted into `rect`; a drawing of its kind until the picture arrives.
pub fn draw_picture(app: &mut App, ui: &egui::Ui, device: &Device, rect: Rect) {
    let painter = ui.painter_at(rect);
    match app.picture(device).and_then(|url| app.images.get(ui.ctx(), &url)) {
        Some(texture) => {
            let size = fit(texture.resolution_vec2(), rect.size());
            painter.image(texture.id(), Rect::from_center_size(rect.center(), size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => super::widgets::device_glyph(&painter, rect.shrink(rect.width().min(rect.height()) * 0.15), &device.kind, theme::text_faint()),
    }
}

/// A frame in the colour of the canvas: where a device is drawn.
pub fn stage_frame() -> Frame {
    Frame::new().fill(theme::well()).stroke(Stroke::new(1.0_f32, theme::border())).corner_radius(CornerRadius::same(theme::RADIUS_SM))
}

#[allow(dead_code)]
pub fn outline(ui: &egui::Ui, rect: Rect, colour: Color32) {
    ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0_f32, colour), StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(serial: &str, name: &str) -> Device {
        Device { serial: serial.into(), name: name.into(), ..Default::default() }
    }

    #[test]
    fn two_devices_of_one_model_are_told_apart_by_their_serials() {
        let snap = Snapshot {
            devices: vec![device("BLE445ECD583460", "Razer Kraken Kitty V2 BT"), device("BLE445ECD583560", "Razer Kraken Kitty V2 BT"), device("PM1", "Razer Viper")],
            ..Default::default()
        };
        assert_eq!(title(&snap.devices[0], &snap), "Kraken Kitty V2 BT · 3460");
        assert_eq!(title(&snap.devices[1], &snap), "Kraken Kitty V2 BT · 3560");
        assert_eq!(title(&snap.devices[2], &snap), "Viper");
    }

    #[test]
    fn a_name_given_in_studio_is_used_as_it_was_typed() {
        let mut snap = Snapshot { devices: vec![device("PM1", "Razer Basilisk V3 Pro"), device("PM2", "Razer Viper")], ..Default::default() };
        snap.names.insert("PM1".into(), " Desk mouse ".into());
        snap.names.insert("PM2".into(), "   ".into());
        assert_eq!(title(&snap.devices[0], &snap), "Desk mouse");
        // A name of only spaces is no name.
        assert_eq!(title(&snap.devices[1], &snap), "Viper");
    }
}
