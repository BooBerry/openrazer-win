//! The window's life outside egui: one instance, the tray icon, show and hide.
//!
//! Showing and hiding go straight through Win32 rather than egui viewport
//! commands, which need a frame to run and so would wait forever on a window
//! that is out of sight.
//!
//! "Hidden in the tray" is not a hidden window. A hidden window gets no paint
//! messages, and eframe, once anything asks for a repaint, polls for the paint
//! that never comes: a whole CPU core for as long as the window stays hidden
//! (issue #28). So the window is parked instead: minimized, which keeps paint
//! messages coming, and made a tool window, which keeps it off the taskbar and
//! out of Alt+Tab. Windows keeps minimized windows off the screen.

use openrazer_studio_core::t;

pub const WINDOW_TITLE: &str = "OpenRazer Studio";

#[cfg(windows)]
mod win {
    use super::WINDOW_TITLE;
    use crate::settings::WindowPlace;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW,
        NOTIFYICON_VERSION_4,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, FindWindowW, GetWindow, GetWindowLongPtrW, GetWindowPlacement, IsIconic, IsWindowVisible, LoadIconW,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPlacement, ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, GW_HWNDPREV, HWND_MESSAGE,
        IDI_WARNING, SPI_GETWORKAREA, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, SW_SHOWMINNOACTIVE, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
        WPF_SETMINPOSITION, WS_EX_APPWINDOW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn find(title: &str) -> Option<HWND> {
        let title = wide(title);
        let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if hwnd.is_null() {
            None
        } else {
            Some(hwnd)
        }
    }

    fn window() -> Option<HWND> {
        find(WINDOW_TITLE)
    }

    /// True if this is the only control panel in the session.
    pub fn claim_single_instance() -> bool {
        let name = wide("Local\\openrazer-studio");
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            // Deliberately never closed: held for the life of the process.
            !handle.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
        }
    }

    /// Whether the window is parked. Read from the window itself: another
    /// Studio process may be the one showing it.
    fn parked(hwnd: HWND) -> bool {
        unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 }
    }

    /// Change the extended style. The taskbar only notices while the window
    /// is hidden, hence the SW_HIDE first.
    fn set_tool_window(hwnd: HWND, tool: bool) {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let style = if tool { (style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW } else { style & !WS_EX_TOOLWINDOW };
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style as isize);
        }
    }

    pub fn show() {
        if let Some(hwnd) = window() {
            unsafe {
                if parked(hwnd) {
                    set_tool_window(hwnd, false);
                    ShowWindow(hwnd, SW_RESTORE);
                } else if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }

    /// A window's edges as they are seen, without the invisible border around them.
    fn edges(hwnd: HWND) -> Option<RECT> {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let size = std::mem::size_of::<RECT>() as u32;
        let got = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut rect).cast::<c_void>(), size) };
        (got >= 0).then_some(rect)
    }

    /// Whether `hwnd` is an ordinary window lying over `ours`: not the
    /// taskbar, the tray's own flyout or an overlay, which are always on top.
    fn in_the_way(hwnd: HWND, ours: &RECT) -> bool {
        unsafe {
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return false;
            }
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if style & (WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0 {
                return false;
            }
            // On another virtual desktop, or an app Windows has suspended.
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast::<c_void>(), 4);
            if cloaked != 0 {
                return false;
            }
        }
        edges(hwnd).is_some_and(|r| r.left < ours.right && ours.left < r.right && r.top < ours.bottom && ours.top < r.bottom)
    }

    /// A click on the tray icon: the window goes back to the tray if it is in
    /// plain sight, and comes up if it is not.
    pub fn toggle() {
        let in_sight = window().is_some_and(|hwnd| {
            let shown = unsafe { !parked(hwnd) && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 };
            shown && edges(hwnd).is_some_and(|ours| {
                let above = |hwnd| Some(unsafe { GetWindow(hwnd, GW_HWNDPREV) }).filter(|hwnd| !hwnd.is_null());
                // Windows come and go while they are walked: not for ever.
                !std::iter::successors(above(hwnd), |hwnd| above(*hwnd)).take(1000).any(|hwnd| in_the_way(hwnd, &ours))
            })
        });
        if in_sight {
            hide();
        } else {
            show();
        }
    }

    /// Windows 11's round corners on the window called `title`, which has no frame to have them.
    pub fn round_corners(title: &str) {
        if let Some(hwnd) = find(title) {
            let round = DWMWCP_ROUND;
            unsafe { DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast::<c_void>(), 4) };
        }
    }

    /// Where a window of `size` points goes at the bottom of the main display, above the taskbar.
    pub fn above_taskbar(size: egui::Vec2, pixels_per_point: f32) -> Option<egui::Pos2> {
        let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: SPI_GETWORKAREA writes the one RECT it is given.
        let got = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) };
        if got == 0 || pixels_per_point <= 0.0 {
            return None;
        }
        let point = |pixels: i32| pixels as f32 / pixels_per_point;
        Some(egui::pos2((point(area.left) + point(area.right) - size.x) / 2.0, point(area.bottom) - size.y - 48.0))
    }

    fn copy(into: &mut [u16], text: &str) {
        let text: Vec<u16> = text.encode_utf16().take(into.len() - 1).collect();
        into[..text.len()].copy_from_slice(&text);
    }

    /// A Windows notification: a warning icon is in the tray for as long as it
    /// is up. On a thread of its own, which owns the window behind the icon.
    pub fn notify(title: &str, text: &str) {
        let (title, text) = (title.to_owned(), text.to_owned());
        std::thread::spawn(move || {
            let class = wide("STATIC");
            // SAFETY: a message-only window of a class Windows has, made, used
            // and destroyed on this thread; NOTIFYICONDATAW is plain data whose
            // empty state is all zeroes.
            unsafe {
                let nothing = std::ptr::null_mut();
                let hwnd = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, nothing, nothing, std::ptr::null());
                if hwnd.is_null() {
                    return;
                }
                let mut data: NOTIFYICONDATAW = std::mem::zeroed();
                data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                data.hWnd = hwnd;
                data.uID = 1;
                // The icon first: a notification asked for along with it is often dropped.
                data.uFlags = NIF_ICON | NIF_TIP;
                data.hIcon = LoadIconW(nothing, IDI_WARNING);
                copy(&mut data.szTip, &title);
                if Shell_NotifyIconW(NIM_ADD, &data) != 0 {
                    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                    Shell_NotifyIconW(NIM_SETVERSION, &data);
                    data.uFlags = NIF_INFO;
                    data.dwInfoFlags = NIIF_WARNING;
                    copy(&mut data.szInfoTitle, &title);
                    copy(&mut data.szInfo, &text);
                    Shell_NotifyIconW(NIM_MODIFY, &data);
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    Shell_NotifyIconW(NIM_DELETE, &data);
                }
                DestroyWindow(hwnd);
            }
        });
    }

    /// Put the window in the tray. See the top of this file for why it is
    /// parked, not hidden.
    pub fn hide() {
        if let Some(hwnd) = window() {
            if parked(hwnd) {
                return;
            }
            set_tool_window(hwnd, true);
            // Minimized where it cannot be seen: a minimized tool window would
            // otherwise sit as a stub in the screen's bottom-left corner.
            unsafe {
                let mut place: WINDOWPLACEMENT = std::mem::zeroed();
                place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
                GetWindowPlacement(hwnd, &mut place);
                // Keep "restore to maximized": without it a maximized window
                // came back from the tray at its smaller size.
                let maximized = place.showCmd == SW_SHOWMAXIMIZED as u32 || place.flags & WPF_RESTORETOMAXIMIZED != 0;
                place.flags = WPF_SETMINPOSITION | if maximized { WPF_RESTORETOMAXIMIZED } else { 0 };
                place.ptMinPosition = POINT { x: -32000, y: -32000 };
                place.showCmd = SW_SHOWMINNOACTIVE as u32;
                SetWindowPlacement(hwnd, &place);
            }
        }
    }

    fn placement_of(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
        // SAFETY: WINDOWPLACEMENT is plain data, zeroed, with its length set.
        unsafe {
            let mut place: WINDOWPLACEMENT = std::mem::zeroed();
            place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            (GetWindowPlacement(hwnd, &mut place) != 0).then_some(place)
        }
    }

    /// Where the window is, to open there next time. Windows keeps the
    /// restored rectangle while the window is maximized, minimized or parked
    /// in the tray, so this is right in every state.
    pub fn placement() -> Option<WindowPlace> {
        let hwnd = window()?;
        let place = placement_of(hwnd)?;
        let r = place.rcNormalPosition;
        if r.right <= r.left || r.bottom <= r.top {
            return None;
        }
        let iconic = unsafe { IsIconic(hwnd) != 0 };
        let maximized = place.showCmd == SW_SHOWMAXIMIZED as u32 || (iconic && place.flags & WPF_RESTORETOMAXIMIZED != 0);
        Some(WindowPlace { left: r.left, top: r.top, right: r.right, bottom: r.bottom, maximized })
    }

    /// Put the window, not yet shown, back at `saved`'s restored rectangle.
    /// Done in physical pixels, as Windows gave them, so a monitor at another
    /// scale than the main one gets the same size back. Windows moves a
    /// rectangle that is on no monitor now (one unplugged since) onto one.
    /// Maximizing is left to egui, which has to know about it.
    pub fn restore_placement(saved: &WindowPlace) {
        let Some(hwnd) = window() else { return };
        let Some(mut place) = placement_of(hwnd) else { return };
        place.rcNormalPosition = RECT { left: saved.left, top: saved.top, right: saved.right, bottom: saved.bottom };
        place.flags = 0;
        // SW_HIDE moves the window without showing it: eframe shows it once
        // its first frame is drawn.
        place.showCmd = if unsafe { IsWindowVisible(hwnd) } != 0 { SW_SHOW as u32 } else { SW_HIDE as u32 };
        // Twice: moving onto a monitor at another scale makes winit rescale
        // the window, and the second time, already there, the size stays.
        unsafe {
            SetWindowPlacement(hwnd, &place);
            SetWindowPlacement(hwnd, &place);
        }
    }

    /// If the window is parked in the tray, have it come back maximized when
    /// it is opened, and say so; otherwise leave it alone.
    pub fn restore_to_maximized() -> bool {
        let Some(hwnd) = window() else { return false };
        if !parked(hwnd) {
            return false;
        }
        let Some(mut place) = placement_of(hwnd) else { return false };
        // As `hide` leaves it: minimized out of sight, not activated.
        place.flags = WPF_SETMINPOSITION | WPF_RESTORETOMAXIMIZED;
        place.ptMinPosition = POINT { x: -32000, y: -32000 };
        place.showCmd = SW_SHOWMINNOACTIVE as u32;
        unsafe { SetWindowPlacement(hwnd, &place) };
        true
    }
}

#[cfg(not(windows))]
mod win {
    use crate::settings::WindowPlace;

    pub fn claim_single_instance() -> bool {
        true
    }
    pub fn show() {}
    pub fn hide() {}
    pub fn toggle() {}
    pub fn round_corners(_title: &str) {}
    pub fn notify(_title: &str, _text: &str) {}
    pub fn above_taskbar(_size: egui::Vec2, _pixels_per_point: f32) -> Option<egui::Pos2> {
        None
    }
    pub fn placement() -> Option<WindowPlace> {
        None
    }
    pub fn restore_placement(_saved: &WindowPlace) {}
    pub fn restore_to_maximized() -> bool {
        false
    }
}

pub use win::{above_taskbar, claim_single_instance, hide, notify, placement, restore_placement, restore_to_maximized, round_corners, show, toggle};

/// The program's icon: a green ring with a bright core, drawn rather than
/// shipped, so the tray, the window and the executable all agree.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let c = (s - 1.0) / 2.0;
    let mix = |from: [f32; 3], to: [f32; 3], t: f32| [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * t);
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            // Antialiased "inside a circle of this radius".
            let inside = |radius: f32| (radius - d + 0.5).clamp(0.0, 1.0);
            let mut colour = [18.0, 22.0, 28.0];
            colour = mix(colour, [68.0, 214.0, 44.0], inside(s * 0.44) * (1.0 - inside(s * 0.31)));
            colour = mix(colour, [184.0, 255.0, 168.0], inside(s * 0.15));
            let i = ((y * size + x) * 4) as usize;
            pixels[i] = colour[0] as u8;
            pixels[i + 1] = colour[1] as u8;
            pixels[i + 2] = colour[2] as u8;
            pixels[i + 3] = (inside(s * 0.48) * 255.0) as u8;
        }
    }
    pixels
}

/// What a battery icon of its own says with its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charge {
    Normal,
    /// At or under the charge the low-battery warning comes at.
    Low,
    Charging,
    /// The last level it reported, from a device not here now.
    Offline,
}

/// A device's battery as an icon of its own in the tray (issue #45).
#[derive(Clone, Debug, PartialEq)]
pub struct BatteryIcon {
    /// What the battery is filed under.
    pub key: String,
    pub tooltip: String,
    /// 0 to 100.
    pub level: u8,
    pub charge: Charge,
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

/// The colours of a battery icon on one taskbar, RGBA.
struct Ink {
    /// The outline and the number: the taskbar's own text colour.
    ink: [u8; 4],
    /// The same, faded: a device that is not here now.
    faint: [u8; 4],
    low: [u8; 4],
    charging: [u8; 4],
    /// The fill is made stronger: the taskbar is close to one of the state
    /// colours, and a faint tint of it would not show.
    strong: bool,
}

impl Ink {
    fn for_look(look: &crate::taskbar::Look) -> Ink {
        if !look.dark {
            // A shade darker on light, to stay as readable as on dark.
            return Ink { ink: [26, 26, 26, 255], faint: [0, 0, 0, 92], low: [205, 38, 44, 255], charging: [24, 135, 12, 255], strong: false };
        }
        let mut ink = Ink { ink: [255, 255, 255, 255], faint: [255, 255, 255, 97], low: [255, 90, 95, 255], charging: [70, 214, 44, 255], strong: false };
        // A taskbar painted red or green would swallow the colour that matches
        // it: that one goes lighter, and the fills stronger.
        match look.accent.map(hue) {
            Some(Some(h)) if !(30.0..330.0).contains(&h) => (ink.low, ink.strong) = ([255, 170, 172, 255], true),
            Some(Some(h)) if (75.0..165.0).contains(&h) => (ink.charging, ink.strong) = ([160, 255, 140, 255], true),
            _ => {}
        }
        ink
    }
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

/// A battery icon, `look.size` pixels a side, RGBA: a battery outline in the
/// taskbar's ink, filled to `level` with a see-through tint of the state's
/// colour (Mica shows through it as through the taskbar), the number inside
/// it in block digits, and its tip green while charging.  A device that is
/// away is faded, its outline dotted.
///
/// Drawn on whole pixels at the tray's own size rather than scaled down from
/// a bigger picture: at 16 to 32 pixels, scaling blurs digits and lines.
pub fn battery_rgba(level: u8, charge: Charge, look: &crate::taskbar::Look) -> Vec<u8> {
    let size = look.size.clamp(16, 64) as usize;
    let colours = Ink::for_look(look);
    let away = charge == Charge::Offline;
    let edge = if away { colours.faint } else { colours.ink };
    let tone = match charge {
        Charge::Normal => colours.ink,
        Charge::Low => colours.low,
        Charge::Charging => colours.charging,
        Charge::Offline => colours.faint,
    };
    let round = |v: f32| v.round() as usize;
    // The outline, its tip, and the body inside them.
    let line = if size >= 32 { 2 } else { 1 };
    let tip_w = round(size as f32 / 14.0).max(1);
    let tip_h = round(size as f32 * 0.34).max(3);
    let (x0, x1) = (0, size - tip_w - round(size as f32 / 32.0).max(1));
    let y0 = round(size as f32 * 0.15);
    let y1 = size - y0;
    let (in_x, in_y, in_w, in_h) = (x0 + line, y0 + line, x1 - x0 - 2 * line, y1 - y0 - 2 * line);

    let mut pixels = vec![0u8; size * size * 4];
    let mut put = |x: usize, y: usize, colour: [u8; 4]| {
        let i = (y * size + x) * 4;
        pixels[i..i + 4].copy_from_slice(&colour);
    };

    // The fill, a tint: stronger when something needs looking at.
    let level = level.min(100);
    let mut alpha = match charge {
        Charge::Normal => 0.24,
        Charge::Low | Charge::Charging => 0.34,
        Charge::Offline => 0.14,
    };
    if colours.strong && charge != Charge::Normal {
        alpha += 0.16;
    }
    let tint = [tone[0], tone[1], tone[2], (f32::from(tone[3]) * alpha) as u8];
    let fill = ((in_w as f32 * f32::from(level) / 100.0).round() as usize).clamp(1, in_w);
    for y in in_y..in_y + in_h {
        for x in in_x..in_x + fill {
            put(x, y, tint);
        }
    }

    // The outline, its corners cut; every other pixel of it when away.
    for x in x0 + 1..x1 - 1 {
        if away && x % 2 == 1 {
            continue;
        }
        for k in 0..line {
            put(x, y0 + k, edge);
            put(x, y1 - 1 - k, edge);
        }
    }
    for y in y0 + 1..y1 - 1 {
        if away && y % 2 == 1 {
            continue;
        }
        for k in 0..line {
            put(x0 + k, y, edge);
            put(x1 - 1 - k, y, edge);
        }
    }
    let tip_y = (size - tip_h) / 2;
    for y in tip_y..tip_y + tip_h {
        for x in size - tip_w..size {
            put(x, y, if charge == Charge::Charging { colours.charging } else { edge });
        }
    }

    // The number, as big as fits with a gap to the outline. A full battery at
    // the smallest sizes has no room for "100": it says so by being full.
    let text = level.to_string();
    let pad = round(size as f32 / 12.0).max(1);
    let width = |scale: usize| text.len() * 3 * scale + (text.len() - 1) * scale;
    let Some(scale) = [3, 2, 1].into_iter().find(|&scale| width(scale) + 2 * pad <= in_w && 5 * scale + 2 * pad <= in_h) else {
        return pixels;
    };
    let digits_ink = if charge == Charge::Normal { colours.ink } else { tone };
    let (left, top) = (in_x + (in_w - width(scale)) / 2, in_y + (in_h - 5 * scale) / 2);
    for (n, digit) in text.bytes().map(|b| usize::from(b - b'0')).enumerate() {
        let x_start = left + n * 4 * scale;
        for (row, bits) in DIGITS[digit].iter().enumerate() {
            for column in 0..3 {
                if bits & (0b100 >> column) == 0 {
                    continue;
                }
                for y in top + row * scale..top + (row + 1) * scale {
                    for x in x_start + column * scale..x_start + (column + 1) * scale {
                        put(x, y, digits_ink);
                    }
                }
            }
        }
    }
    pixels
}

pub enum TrayAction {
    Open,
    /// The icon was clicked.
    Toggle,
    RestartDaemon,
    Quit,
}

/// The tray icon and its menu.  Must be built on the UI thread and kept alive.
pub struct Tray {
    icon: tray_icon::TrayIcon,
    menu: tray_icon::menu::Menu,
    /// The devices' lines at the top of the menu, and the line under them.
    rows: Vec<tray_icon::menu::MenuItem>,
    divider: tray_icon::menu::PredefinedMenuItem,
    /// The batteries with icons of their own, as each was last drawn.
    batteries: Vec<(BatteryIcon, tray_icon::TrayIcon)>,
    /// The taskbar they were drawn for: when it changes, all are drawn again.
    look: crate::taskbar::Look,
}

impl Tray {
    pub fn new(on_action: impl Fn(TrayAction) + Send + Sync + 'static) -> Option<Tray> {
        use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
        use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

        let open = MenuItem::new(t("Open OpenRazer Studio"), true, None);
        let restart = MenuItem::new(t("Restart the daemon"), true, None);
        let quit = MenuItem::new(t("Quit"), true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &restart, &PredefinedMenuItem::separator(), &quit]).ok()?;
        let icon = Icon::from_rgba(icon_rgba(32), 32, 32).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip(WINDOW_TITLE)
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let on_action = std::sync::Arc::new(on_action);
        let (open_id, restart_id, quit_id) = (open.id().clone(), restart.id().clone(), quit.id().clone());
        let menu_action = on_action.clone();
        let on_menu: std::sync::Arc<dyn Fn(MenuEvent) + Send + Sync> = std::sync::Arc::new(move |event: MenuEvent| {
            if event.id == open_id {
                menu_action(TrayAction::Open);
            } else if event.id == restart_id {
                menu_action(TrayAction::RestartDaemon);
            } else if event.id == quit_id {
                menu_action(TrayAction::Quit);
            }
        });
        MenuEvent::set_event_handler(Some(on_menu));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                on_action(TrayAction::Toggle);
            }
        }));
        Some(Tray { icon: tray, menu, rows: Vec::new(), divider: PredefinedMenuItem::separator(), batteries: Vec::new(), look: crate::taskbar::Look::default() })
    }

    /// Show `wanted`, each as an icon of its own beside Studio's, drawn for
    /// the taskbar as it looks now; one no longer wanted goes.  A click on one
    /// opens Studio, as on Studio's own: that handler is the same for every icon.
    pub fn set_batteries(&mut self, wanted: &[BatteryIcon], look: crate::taskbar::Look) {
        use tray_icon::{Icon, TrayIconBuilder};

        // Light switched to dark, or the scaling changed: every icon anew.
        let restyled = look != self.look;
        self.look = look;
        self.batteries.retain(|(shown, _)| wanted.iter().any(|w| w.key == shown.key));
        for battery in wanted {
            let picture = || Icon::from_rgba(battery_rgba(battery.level, battery.charge, &look), look.size.clamp(16, 64), look.size.clamp(16, 64)).ok();
            match self.batteries.iter_mut().find(|(shown, _)| shown.key == battery.key) {
                Some((shown, _)) if shown == battery && !restyled => {}
                Some((shown, icon)) => {
                    if restyled || (shown.level, shown.charge) != (battery.level, battery.charge) {
                        let _ = icon.set_icon(picture());
                    }
                    if shown.tooltip != battery.tooltip {
                        let _ = icon.set_tooltip(Some(&battery.tooltip));
                    }
                    *shown = battery.clone();
                }
                None => {
                    let Some(picture) = picture() else { continue };
                    if let Ok(icon) = TrayIconBuilder::new().with_icon(picture).with_tooltip(&battery.tooltip).build() {
                        self.batteries.push((battery.clone(), icon));
                    }
                }
            }
        }
    }

    /// Show each device's line at the top of the menu, and in the tooltip.
    pub fn set_devices(&mut self, lines: &[String]) {
        use tray_icon::menu::MenuItem;

        let _ = self.icon.set_tooltip(Some(tooltip(lines)));
        if !self.rows.is_empty() && lines.is_empty() {
            let _ = self.menu.remove(&self.divider);
        }
        for row in self.rows.drain(lines.len().min(self.rows.len())..) {
            let _ = self.menu.remove(&row);
        }
        for (row, line) in self.rows.iter().zip(lines) {
            row.set_text(line);
        }
        let had = self.rows.len();
        for (i, line) in lines.iter().enumerate().skip(had) {
            // To be read, not clicked.
            let row = MenuItem::new(line, false, None);
            if self.menu.insert(&row, i).is_err() {
                break;
            }
            self.rows.push(row);
        }
        if had == 0 && !self.rows.is_empty() {
            let _ = self.menu.insert(&self.divider, self.rows.len());
        }
    }
}

/// The tray icon's tooltip: Studio's name, then each device's battery (issue
/// #30). Windows shows 127 characters at most, so as many whole lines as fit.
fn tooltip(lines: &[String]) -> String {
    let mut text = WINDOW_TITLE.to_string();
    for line in lines {
        if text.chars().count() + 1 + line.chars().count() > 127 {
            break;
        }
        text.push('\n');
        text.push_str(line);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::taskbar::Look;

    const DARK: Look = Look { dark: true, accent: None, size: 24 };
    const LIGHT: Look = Look { dark: false, accent: None, size: 24 };

    fn pixel(pixels: &[u8], size: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * size + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    }

    #[test]
    fn a_battery_icon_is_an_outline_in_the_taskbars_ink_with_its_level_inside() {
        // At 24 px: the body is x 0..21 and y 4..20, the tip at x 22..24.
        let pixels = battery_rgba(42, Charge::Normal, &DARK);
        assert_eq!(pixels.len(), 24 * 24 * 4);
        // Nothing above the battery, and its corners cut.
        assert_eq!(pixel(&pixels, 24, 10, 1)[3], 0);
        assert_eq!(pixel(&pixels, 24, 0, 4)[3], 0);
        assert_eq!(pixel(&pixels, 24, 5, 4), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixels, 24, 23, 12), [255, 255, 255, 255]);
        // "4" in 2-pixel blocks from (3, 7): a bar down its left, a gap beside.
        assert_eq!(pixel(&pixels, 24, 3, 7), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixels, 24, 3, 11), [255, 255, 255, 255]);
        // The gap shows the fill, a see-through tint, up to 42% of the body.
        assert_eq!(pixel(&pixels, 24, 5, 7), [255, 255, 255, 61]);
        assert_eq!(pixel(&pixels, 24, 15, 18)[3], 0);
    }

    #[test]
    fn a_light_taskbar_gets_dark_ink_and_darker_state_colours() {
        let pixels = battery_rgba(42, Charge::Normal, &LIGHT);
        assert_eq!(pixel(&pixels, 24, 5, 4), [26, 26, 26, 255]);
        let low = battery_rgba(9, Charge::Low, &LIGHT);
        // The digit "9" starts at the top-left of its block.
        let ink: Vec<[u8; 4]> = (0..24).flat_map(|y| (0..24).map(move |x| (x, y))).map(|(x, y)| pixel(&low, 24, x, y)).collect();
        assert!(ink.contains(&[205, 38, 44, 255]));
    }

    #[test]
    fn charging_turns_the_tip_green_and_an_absent_device_is_dotted() {
        let charging = battery_rgba(60, Charge::Charging, &DARK);
        assert_eq!(pixel(&charging, 24, 23, 12), [70, 214, 44, 255]);
        let away = battery_rgba(40, Charge::Offline, &DARK);
        assert_eq!(pixel(&away, 24, 2, 4), [255, 255, 255, 97]);
        assert_eq!(pixel(&away, 24, 3, 4)[3], 0);
    }

    #[test]
    fn a_full_battery_has_no_room_for_its_number_at_the_smallest_size() {
        let small = Look { size: 16, ..DARK };
        let full = battery_rgba(100, Charge::Normal, &small);
        assert_eq!(full.len(), 16 * 16 * 4);
        // Inside the outline there is only the fill: no digit in solid ink.
        assert!((3..13).all(|y| (1..13).all(|x| pixel(&full, 16, x, y) != [255, 255, 255, 255])));
        // At 32 px, "100" fits.
        let big = battery_rgba(100, Charge::Normal, &Look { size: 32, ..DARK });
        assert!((8..24).any(|y| (3..26).any(|x| pixel(&big, 32, x, y) == [255, 255, 255, 255])));
    }

    #[test]
    fn a_red_accent_on_the_taskbar_makes_the_low_colour_lighter() {
        let red = Look { accent: Some([196, 43, 28]), ..DARK };
        let blue = Look { accent: Some([0, 120, 212]), ..DARK };
        let ink = |look: &Look| -> Vec<[u8; 4]> {
            let pixels = battery_rgba(12, Charge::Low, look);
            (0..24).flat_map(|y| (0..24).map(move |x| (x, y))).map(|(x, y)| pixel(&pixels, 24, x, y)).collect()
        };
        assert!(ink(&red).contains(&[255, 170, 172, 255]));
        assert!(ink(&blue).contains(&[255, 90, 95, 255]));
        assert_eq!(battery_rgba(250, Charge::Offline, &DARK), battery_rgba(100, Charge::Offline, &DARK));
    }

    #[test]
    fn the_tooltip_is_cut_at_a_whole_line() {
        let lines: Vec<String> = (0..9).map(|i| format!("Basilisk V3 Pro {i}: 80%")).collect();
        let tip = tooltip(&lines);
        assert!(tip.chars().count() <= 127 && tip.ends_with("80%"));
        assert_eq!(tip.lines().next(), Some(WINDOW_TITLE));
        assert_eq!(tooltip(&[]), WINDOW_TITLE);
    }
}
