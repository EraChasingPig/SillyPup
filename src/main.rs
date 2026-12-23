#![windows_subsystem = "windows"]
mod atlas;
mod clips;
mod focus;
mod menu;
mod pet;
mod render;
mod theme;
use pet::Pet;
use render::Surface;
use std::{fs, mem::*, ptr::*, time::Instant};
use theme::ThemeMode;
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{LibraryLoader::*, Registry::*, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};
const TRAY: u32 = WM_APP + 1;
const MSG_SYSTEM_THEME: u32 = WM_APP + 5;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn startup(change: Option<bool>) -> bool {
    unsafe {
        let mut k = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut k,
        ) != 0
        {
            return false;
        }
        let name = w!("SillyPup");
        match change {
            Some(true) => {
                let value = wide(&format!(
                    "\"{}\"",
                    std::env::current_exe().unwrap().display()
                ));
                RegSetValueExW(
                    k,
                    name,
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as _,
                );
            }
            Some(false) => {
                RegDeleteValueW(k, name);
            }
            None => (),
        }
        let exists = RegQueryValueExW(k, name, null_mut(), null_mut(), null_mut(), null_mut()) == 0;
        RegCloseKey(k);
        exists
    }
}
fn show_menu(
    h: HWND,
    pt: POINT,
    top: bool,
    hidden: bool,
    minutes: u32,
    running: bool,
    theme_mode: ThemeMode,
    dark: bool,
) -> usize {
    menu::show(
        h,
        pt,
        &menu::MenuState {
            top,
            hidden,
            startup: startup(None),
            minutes,
            running,
            theme_mode,
            dark,
        },
    )
}
unsafe extern "system" fn proc(h: HWND, msg: u32, a: usize, b: isize) -> isize {
    unsafe {
        match msg {
            WM_CLOSE => {
                PostQuitMessage(0);
                0
            }
            WM_POWERBROADCAST if a == PBT_APMRESUMEAUTOMATIC as usize => {
                PostMessageW(h, WM_APP + 4, 0, 0);
                1
            }
            WM_SETTINGCHANGE if theme::is_theme_setting_change(b) => {
                PostMessageW(h, MSG_SYSTEM_THEME, 0, 0);
                0
            }
            WM_THEMECHANGED => {
                PostMessageW(h, MSG_SYSTEM_THEME, 0, 0);
                0
            }
            TRAY => {
                if matches!(b as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
                    PostMessageW(h, WM_APP + 2, 0, 0);
                }
                0
            }
            _ => DefWindowProcW(h, msg, a, b),
        }
    }
}
fn main() {
    unsafe {
        let lock = CreateMutexW(null(), 0, w!("Local\\SillyPup.Rust"));
        if lock.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let config = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("SillyPup");
        let _ = fs::create_dir_all(&config);
        let scale = config.join("size.txt");
        let n = fs::read_to_string(&scale)
            .ok()
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(300)
            .clamp(180, 480);
        let mut theme_mode = ThemeMode::load(&config);
        let mut dark = theme_mode.is_dark();
        let inst = GetModuleHandleW(null());
        let class = w!("SillyPupNative");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hIcon: LoadIconW(inst, 1 as *const u16),
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let window = |extra| {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOPMOST | extra,
                class,
                w!("SillyPup"),
                WS_POPUP,
                0,
                0,
                n,
                n,
                null_mut(),
                null_mut(),
                inst,
                null(),
            )
        };
        let h = window(0);
        let fruit = window(WS_EX_TRANSPARENT);
        assert!(!h.is_null() && !fruit.is_null());
        let mut atlas = atlas::Atlas::default();
        let mut tray = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: h,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(inst, 1 as *const u16),
            ..zeroed()
        };
        if tray.hIcon.is_null() {
            tray.hIcon = LoadIconW(null_mut(), IDI_APPLICATION)
        }
        // SemVer forbids leading zeroes in numeric prerelease identifiers.
        let version = env!("CARGO_PKG_VERSION");
        let version = match version
            .split_once("-Beta.")
            .and_then(|(date, time)| time.split_once('.').map(|(h, m)| (date, h, m)))
        {
            Some((date, h, m)) => format!("{date}-Beta.{h:0>2}.{m:0>2}"),
            None => version.to_string(),
        };
        let tip = wide(&format!("SillyPup {version}"));
        tray.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(NIM_ADD, &tray);
        let mut area: RECT = zeroed();
        let work = |r: &mut RECT| {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, std::ptr::from_mut(r).cast(), 0);
        };
        work(&mut area);
        let mut pet = Pet::new(n, area.right - n - 20, area.bottom - n);
        let mut surf = Surface::new(n);
        let mut apple = Surface::new(40);
        apple.draw(include_bytes!("renderer/src/assets/apple.png"), false);
        let (mut hidden, mut top) = (false, true);
        let mut drag = None;
        let mut prev = ("", 0, false);
        let mut size = n;
        let mut last = Instant::now();
        let file = config.join("minutes.txt");
        let mut minutes = fs::read_to_string(&file)
            .ok()
            .and_then(|s| focus::minutes(&s))
            .unwrap_or(25);
        let mut clock = focus::Clock::default();
        let mut label = focus::Label::new(dark);
        let mut prompt: HWND = null_mut();
        let mut msg: MSG = zeroed();
        let apply_theme = |mode: ThemeMode,
                           cur_dark: &mut bool,
                           lbl: &mut focus::Label,
                           dlg: HWND| {
            let next_dark = mode.is_dark();
            if *cur_dark != next_dark {
                *cur_dark = next_dark;
                lbl.set_dark(next_dark);
                if !dlg.is_null() && IsWindow(dlg) != 0 {
                    PostMessageW(dlg, focus::MSG_SET_THEME, next_dark as usize, 0);
                }
            }
        };
        SetTimer(h, 1, 16, None);
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !prompt.is_null() && IsWindow(prompt) == 0 {
                prompt = null_mut();
            }
            if msg.hwnd != h {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
            let mut p: POINT = zeroed();
            GetCursorPos(&mut p);
            let mut choice = 0;
            match msg.message {
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                    SetCapture(h);
                    pet.input();
                    drag = Some((msg.message == WM_LBUTTONDOWN, p, pet.x, pet.y, pet.n, false));
                }
                WM_MOUSEMOVE => {
                    if let Some((left, start, x, y, s, active)) = &mut drag {
                        let (dx, dy) = (p.x - start.x, p.y - start.y);
                        if !*active && dx.abs() + dy.abs() > 6 {
                            *active = true;
                            if *left {
                                pet.command(7)
                            }
                        }
                        if *active {
                            if *left {
                                pet.x = *x + dx;
                                pet.y = *y + dy
                            } else {
                                pet.n = (*s + (dx + dy) / 2).clamp(180, 480);
                                pet.x = *x + (*s - pet.n) / 2;
                                pet.y = *y + *s - pet.n
                            }
                            // Move immediately on the input message; don't wait for the next frame timer.
                            SetWindowPos(
                                h,
                                null_mut(),
                                pet.x,
                                pet.y,
                                0,
                                0,
                                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
                            );
                        }
                    }
                }
                WM_LBUTTONUP | WM_RBUTTONUP => {
                    if let Some((left, _, _, _, _, moved)) = drag.take() {
                        ReleaseCapture();
                        match (left, moved) {
                            (true, true) => pet.command(8),
                            (true, false) => pet.command(0),
                            (false, true) => {
                                let _ = fs::write(&scale, pet.n.to_string());
                            }
                            _ => {
                                choice = show_menu(
                                    h,
                                    p,
                                    top,
                                    hidden,
                                    minutes,
                                    clock.running(),
                                    theme_mode,
                                    dark,
                                );
                            }
                        }
                    }
                }
                m if m == WM_APP + 2 => {
                    choice = show_menu(
                        h,
                        p,
                        top,
                        hidden,
                        minutes,
                        clock.running(),
                        theme_mode,
                        dark,
                    );
                }
                m if m == MSG_SYSTEM_THEME => {
                    if theme_mode == ThemeMode::System {
                        apply_theme(theme_mode, &mut dark, &mut label, prompt);
                    }
                }
                focus::CUSTOM if (1..=999).contains(&msg.wParam) => {
                    minutes = msg.wParam as u32;
                    let _ = fs::write(&file, minutes.to_string());
                    choice = 17;
                }
                WM_TIMER if msg.wParam == focus::TIMER => (),
                WM_TIMER => {
                    if hidden {
                        continue;
                    }
                    let dt = last.elapsed().as_secs_f64();
                    last = Instant::now();
                    work(&mut area);
                    let mx = p.x.clamp(
                        area.left + pet.n / 2,
                        (area.right - pet.n / 2).max(area.left + pet.n / 2),
                    );
                    let my = p.y.clamp(
                        area.top + pet.n / 10,
                        (area.bottom - pet.n + pet.n / 10).max(area.top + pet.n / 10),
                    );
                    let i = pet.tick(mx, my, dt);
                    pet.x = pet.x.clamp(area.left, (area.right - pet.n).max(area.left));
                    pet.y = pet.y.clamp(area.top, (area.bottom - pet.n).max(area.top));
                    let key = (pet.clip, i, pet.right);
                    if size != pet.n {
                        size = pet.n;
                        surf = Surface::new(size);
                        prev.0 = "";
                    }
                    if prev != key {
                        surf.draw_frame(atlas.frame(pet.clip, i), pet.right);
                        prev = key;
                        surf.present(h, pet.x, pet.y);
                        if IsWindowVisible(h) == 0 {
                            ShowWindow(h, SW_SHOWNOACTIVATE);
                        }
                    } else if drag.is_some() || pet.clip == "walk_loop" {
                        SetWindowPos(
                            h,
                            null_mut(),
                            pet.x,
                            pet.y,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
                        );
                    }
                    if let Some((x, y)) = pet.apple(p.x, p.y) {
                        apple.present(fruit, x, y);
                        if IsWindowVisible(fruit) == 0 {
                            ShowWindow(fruit, SW_SHOWNOACTIVATE);
                        }
                    } else if IsWindowVisible(fruit) != 0 {
                        ShowWindow(fruit, SW_HIDE);
                    }
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if clock.active() {
                if clock.update(std::time::SystemTime::now()) {
                    pet.focus_stop(true);
                }
                if !clock.active() {
                    KillTimer(h, focus::TIMER);
                }
            }
            match choice {
                0 => (),
                12 => {
                    hidden = !hidden;
                    if hidden {
                        ShowWindow(h, SW_HIDE);
                        ShowWindow(fruit, SW_HIDE);
                        KillTimer(h, 1);
                    } else {
                        prev.0 = "";
                        SetTimer(h, 1, 16, None);
                    }
                }
                13 => {
                    top = !top;
                    SetWindowPos(
                        h,
                        if top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                14 => {
                    startup(Some(!startup(None)));
                }
                15 => {
                    pet.n = 300;
                    let _ = fs::remove_file(&scale);
                }
                16 => break,
                17 => {
                    clock.start(minutes);
                    pet.focus_start();
                    SetTimer(h, focus::TIMER, 250, None);
                }
                18 => {
                    if IsWindow(prompt) == 0 {
                        prompt = focus::prompt(h, minutes, dark);
                    } else {
                        SetForegroundWindow(prompt);
                    }
                }
                19 if clock.running() => {
                    clock.stop();
                    pet.focus_stop(false);
                    KillTimer(h, focus::TIMER);
                }
                19 => (),
                menu::CMD_THEME_SYSTEM => {
                    theme_mode = ThemeMode::System;
                    theme_mode.save(&config);
                    apply_theme(theme_mode, &mut dark, &mut label, prompt);
                }
                menu::CMD_THEME_LIGHT => {
                    theme_mode = ThemeMode::Light;
                    theme_mode.save(&config);
                    apply_theme(theme_mode, &mut dark, &mut label, prompt);
                }
                menu::CMD_THEME_DARK => {
                    theme_mode = ThemeMode::Dark;
                    theme_mode.save(&config);
                    apply_theme(theme_mode, &mut dark, &mut label, prompt);
                }
                id => pet.command(id),
            }
            label.sync(&clock, &pet, &area, hidden, top);
        }
        Shell_NotifyIconW(NIM_DELETE, &tray);
        DestroyWindow(fruit);
        DestroyWindow(h);
        CloseHandle(lock);
    }
}
