//! How the taskbar looks, for the tray's battery icons to fit it: light or
//! dark, its accent colour when it takes one, and the size of its icons.
//! Also the theme Windows has for apps, which Studio follows on Auto.
//!
//! Windows says nothing about the pixels behind an icon: with Mica the
//! wallpaper shows faintly through the taskbar. So the icons take the theme's
//! full-contrast ink, and their fill is see-through, taking the Mica tint as
//! the taskbar does.

use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// The taskbar's own theme, which can differ from the one apps take.
    pub dark: bool,
    /// The theme Windows has for apps: what Studio follows on Auto.
    pub apps_dark: bool,
    /// The accent colour, when the taskbar is painted with it (dark only).
    pub accent: Option<[u8; 3]>,
    /// Pixels a side of a tray icon at the display scaling now: 16 at 100%,
    /// 20 at 125%, 24 at 150%, 32 at 200%.
    pub size: u32,
}

impl Default for Look {
    fn default() -> Look {
        Look { dark: true, apps_dark: true, accent: None, size: 32 }
    }
}

/// The look now, read again once a second: the tray's icons are looked at
/// every frame, the registry need not be. A switch between light and dark,
/// by hand or on a schedule, is seen within the second.
pub fn look() -> Look {
    static SEEN: Mutex<Option<(Instant, Look)>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, look)) = *seen {
        if at.elapsed() < Duration::from_secs(1) {
            return look;
        }
    }
    let look = read();
    *seen = Some((Instant::now(), look));
    look
}

#[cfg(windows)]
fn read() -> Look {
    use winreg::enums::HKEY_CURRENT_USER;
    let user = winreg::RegKey::predef(HKEY_CURRENT_USER);
    let personalize = user.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").ok();
    let value = |name: &str| personalize.as_ref().and_then(|key| key.get_value::<u32, _>(name).ok());
    // Not there on Windows before 1903, whose taskbar is always dark.
    let dark = value("SystemUsesLightTheme") != Some(1);
    let apps_dark = value("AppsUseLightTheme") != Some(1);
    // "Show accent colour on Start and taskbar", offered in dark mode only.
    let accent = (dark && value("ColorPrevalence") == Some(1)).then(|| {
        let c = crate::accent::colour();
        [c.r(), c.g(), c.b()]
    });
    // The small-icon size is the tray's, at the scaling Studio is aware of.
    let size = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows_sys::Win32::UI::WindowsAndMessaging::SM_CXSMICON) };
    Look { dark, apps_dark, accent, size: if size > 0 { (size as u32).clamp(16, 64) } else { 32 } }
}

#[cfg(not(windows))]
fn read() -> Look {
    Look::default()
}
