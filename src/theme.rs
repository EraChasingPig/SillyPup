use cpui::{Color, Theme};
use std::{fs, path::Path, ptr::*};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        System::Registry::*,
    },
    core::w,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }

    pub fn load(config_dir: &Path) -> Self {
        fs::read_to_string(config_dir.join("theme.txt"))
            .ok()
            .map(|s| Self::parse(&s))
            .unwrap_or(Self::System)
    }

    pub fn save(self, config_dir: &Path) {
        let _ = fs::write(config_dir.join("theme.txt"), self.as_str());
    }

    pub fn is_dark(self) -> bool {
        match self {
            Self::System => system_is_dark(),
            Self::Light => false,
            Self::Dark => true,
        }
    }

}

/// Reads Windows personalization setting `AppsUseLightTheme`.
/// Returns `false` (light) if the key or value cannot be read.
pub fn system_is_dark() -> bool {
    unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return false;
        }
        let mut value: u32 = 1;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegQueryValueExW(
            key,
            w!("AppsUseLightTheme"),
            null_mut(),
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        );
        RegCloseKey(key);
        status == 0 && value == 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color,
    pub bg_alpha: f32,
    pub surface: Color,
    pub surface_hover: Color,
    pub surface_active: Color,
    pub border: Color,
    pub border_strong: Color,
    pub divider: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_active: Color,
    pub accent_soft: Color,
    pub accent_text: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub danger_text: Color,
    pub shadow_outer: Color,
    // Win32 COLORREF (0x00BBGGRR) equivalents for GDI
    #[cfg(test)]
    pub win_bg: u32,
    pub bubble_bg: u32,
    pub bubble_border: u32,
    pub bubble_text: u32,
    pub bubble_done_bg: u32,
    pub bubble_done_text: u32,
}

const fn rgb(hex: u32) -> u32 {
    let r = (hex >> 16) & 0xff;
    let g = (hex >> 8) & 0xff;
    let b = hex & 0xff;
    r | (g << 8) | (b << 16)
}

impl Palette {
    pub fn for_dark(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: Color::hex(0x202024),
                bg_alpha: 0.98,
                surface: Color::hex(0x2a2a30),
                surface_hover: Color::hex(0x34343c),
                surface_active: Color::hex(0x3e3e48),
                border: Color::hex(0x383842),
                border_strong: Color::hex(0x4f4f5c),
                divider: Color::hex(0x31313a),
                text: Color::hex(0xf4f4f6),
                text_secondary: Color::hex(0xc4c4ce),
                text_muted: Color::hex(0x8e8e9a),
                accent: Color::hex(0x60a5fa),
                accent_hover: Color::hex(0x78b5ff),
                accent_active: Color::hex(0x3b82f6),
                accent_soft: Color::hex(0x60a5fa).alpha(0.18),
                accent_text: Color::hex(0x0b1220),
                danger: Color::hex(0xf87171),
                danger_soft: Color::hex(0xf87171).alpha(0.16),
                danger_text: Color::hex(0xfca5a5),
                shadow_outer: Color::hex(0x000000).alpha(0.32),
                #[cfg(test)]
                win_bg: rgb(0x202024),
                bubble_bg: rgb(0x23262e),
                bubble_border: rgb(0x3b4252),
                bubble_text: rgb(0x93c5fd),
                bubble_done_bg: rgb(0x2b211a),
                bubble_done_text: rgb(0xfdba74),
            }
        } else {
            Self {
                dark: false,
                bg: Color::hex(0xfdfdfe),
                bg_alpha: 0.985,
                surface: Color::hex(0xf4f5f8),
                surface_hover: Color::hex(0xeef0f5),
                surface_active: Color::hex(0xe3e7f0),
                border: Color::hex(0xe5e7ec),
                border_strong: Color::hex(0xcbd0db),
                divider: Color::hex(0xecedef),
                text: Color::hex(0x1d1d21),
                text_secondary: Color::hex(0x4b4f58),
                text_muted: Color::hex(0x7c8290),
                accent: Color::hex(0x2563eb),
                accent_hover: Color::hex(0x1d4ed8),
                accent_active: Color::hex(0x1e40af),
                accent_soft: Color::hex(0x2563eb).alpha(0.11),
                accent_text: Color::hex(0xffffff),
                danger: Color::hex(0xdc2626),
                danger_soft: Color::hex(0xdc2626).alpha(0.10),
                danger_text: Color::hex(0xdc2626),
                shadow_outer: Color::hex(0x0f172a).alpha(0.11),
                #[cfg(test)]
                win_bg: rgb(0xfdfdfe),
                bubble_bg: rgb(0xf0f6ff),
                bubble_border: rgb(0xc8dcfb),
                bubble_text: rgb(0x1d4ed8),
                bubble_done_bg: rgb(0xfff4ea),
                bubble_done_text: rgb(0xc2410c),
            }
        }
    }

    pub fn cpui_theme(self) -> Theme {
        let base = if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        };
        Theme {
            background: self.bg,
            foreground: self.text,
            surface: self.surface,
            muted: self.surface_hover,
            muted_foreground: self.text_muted,
            border: self.border,
            border_strong: self.border_strong,
            accent: self.accent,
            accent_hover: self.accent_hover,
            accent_active: self.accent_active,
            accent_foreground: self.accent_text,
            danger: self.danger,
            ..base
        }
    }
}

pub fn apply_dwm_window(hwnd: HWND, dark: bool) {
    unsafe {
        let dark_val: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let corner: i32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corner as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

pub fn is_theme_setting_change(lparam: isize) -> bool {
    if lparam == 0 {
        return true;
    }
    unsafe {
        let ptr = lparam as *const u16;
        let mut len = 0usize;
        while len < 64 && *ptr.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        s.eq_ignore_ascii_case("ImmersiveColorSet") || s.eq_ignore_ascii_case("WindowsThemeElement")
    }
}

#[test]
fn theme_mode_roundtrip() {
    assert_eq!(ThemeMode::parse("system"), ThemeMode::System);
    assert_eq!(ThemeMode::parse("light"), ThemeMode::Light);
    assert_eq!(ThemeMode::parse("DARK"), ThemeMode::Dark);
    assert_eq!(ThemeMode::parse("unknown"), ThemeMode::System);
    assert!(!ThemeMode::Light.is_dark());
    assert!(ThemeMode::Dark.is_dark());
    let _ = system_is_dark();
    let light = Palette::for_dark(false);
    let dark = Palette::for_dark(true);
    assert!(!light.dark);
    assert!(dark.dark);
    assert_ne!(light.win_bg, dark.win_bg);
}
