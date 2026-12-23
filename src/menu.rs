use crate::theme::{Palette, ThemeMode};
use cpui::{App, Context, Font, IconName, Offscreen, Rect, Sizing, Ui};
use std::{mem::*, ptr::*};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

// Extra menu action IDs for theme switching (handled in main.rs)
pub const CMD_THEME_SYSTEM: usize = 20;
pub const CMD_THEME_LIGHT: usize = 21;
pub const CMD_THEME_DARK: usize = 22;

#[derive(Clone)]
pub struct MenuState {
    pub top: bool,
    pub hidden: bool,
    pub startup: bool,
    pub minutes: u32,
    pub running: bool,
    pub theme_mode: ThemeMode,
    pub dark: bool,
}

#[derive(Clone, Copy)]
enum Entry {
    Header(&'static str),
    Separator,
    Item {
        id: usize,
        icon: IconName,
        label: Label,
        badge: Option<Badge>,
        checked: bool,
        disabled: bool,
        danger: bool,
    },
}

#[derive(Clone, Copy)]
enum Label {
    Static(&'static str),
    StartFocus(u32),
}

impl Label {
    fn format(self) -> String {
        match self {
            Self::Static(s) => s.to_string(),
            Self::StartFocus(m) => format!("开始专注 {m} 分钟"),
        }
    }
}

#[derive(Clone, Copy)]
enum Badge {
    Text(&'static str),
    Minutes(u32),
    Theme(ThemeMode),
}

impl Badge {
    fn format(self) -> String {
        match self {
            Self::Text(s) => s.to_string(),
            Self::Minutes(m) => format!("{m} 分钟"),
            Self::Theme(t) => t.label().to_string(),
        }
    }
}

fn build_entries(st: &MenuState) -> Vec<Entry> {
    vec![
        Entry::Header("番茄钟"),
        Entry::Item {
            id: 17,
            icon: IconName::Play,
            label: Label::StartFocus(st.minutes),
            badge: if st.running {
                Some(Badge::Text("进行中"))
            } else {
                None
            },
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 18,
            icon: IconName::Timer,
            label: Label::Static("自定义时长…"),
            badge: Some(Badge::Minutes(st.minutes)),
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 19,
            icon: IconName::Stop,
            label: Label::Static("停止专注"),
            badge: None,
            checked: false,
            disabled: !st.running,
            danger: st.running,
        },
        Entry::Separator,
        Entry::Header("互动"),
        Entry::Item {
            id: 1,
            icon: IconName::ArrowLeft,
            label: Label::Static("向左走"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 2,
            icon: IconName::ArrowRight,
            label: Label::Static("向右走"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 3,
            icon: IconName::Pause,
            label: Label::Static("停下"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 4,
            icon: IconName::ArrowUp,
            label: Label::Static("向上跳一层"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 5,
            icon: IconName::ArrowDown,
            label: Label::Static("向下跳一层"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 6,
            icon: IconName::Cherry,
            label: Label::Static("获得苹果"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Separator,
        Entry::Header("动作"),
        Entry::Item {
            id: 9,
            icon: IconName::Cloud,
            label: Label::Static("睡觉"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 10,
            icon: IconName::Edit,
            label: Label::Static("写作业"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 11,
            icon: IconName::Star,
            label: Label::Static("坐下"),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Separator,
        Entry::Header("主题"),
        Entry::Item {
            id: CMD_THEME_SYSTEM,
            icon: IconName::Monitor,
            label: Label::Static("跟随系统"),
            badge: Some(Badge::Theme(if st.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            })),
            checked: st.theme_mode == ThemeMode::System,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: CMD_THEME_LIGHT,
            icon: IconName::Sun,
            label: Label::Static("浅色"),
            badge: None,
            checked: st.theme_mode == ThemeMode::Light,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: CMD_THEME_DARK,
            icon: IconName::Moon,
            label: Label::Static("深色"),
            badge: None,
            checked: st.theme_mode == ThemeMode::Dark,
            disabled: false,
            danger: false,
        },
        Entry::Separator,
        Entry::Header("窗口"),
        Entry::Item {
            id: 12,
            icon: if st.hidden {
                IconName::Eye
            } else {
                IconName::EyeOff
            },
            label: Label::Static(if st.hidden { "显示小笨狗" } else { "隐藏小笨狗" }),
            badge: None,
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 13,
            icon: if st.top {
                IconName::Pin
            } else {
                IconName::PinOff
            },
            label: Label::Static("始终置顶"),
            badge: None,
            checked: st.top,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 14,
            icon: IconName::Zap,
            label: Label::Static("开机自启"),
            badge: None,
            checked: st.startup,
            disabled: false,
            danger: false,
        },
        Entry::Item {
            id: 15,
            icon: IconName::RotateCcw,
            label: Label::Static("恢复大小"),
            badge: Some(Badge::Text("300px")),
            checked: false,
            disabled: false,
            danger: false,
        },
        Entry::Separator,
        Entry::Item {
            id: 16,
            icon: IconName::LogOut,
            label: Label::Static("退出"),
            badge: None,
            checked: false,
            disabled: false,
            danger: true,
        },
    ]
}

const PAD_SHADOW: f32 = 12.0;
const MENU_W: f32 = 228.0;
const PAD_X: f32 = 6.0;
const PAD_Y: f32 = 6.0;
const ROW_H: f32 = 27.0;
const HEADER_H: f32 = 19.0;
const SEP_H: f32 = 9.0;

struct Layout {
    width: f32,
    height: f32,
    panel: Rect,
    entries: Vec<(Entry, Rect)>,
}

fn layout_menu(entries: &[Entry]) -> Layout {
    let mut y = PAD_SHADOW + PAD_Y;
    let mut out = Vec::with_capacity(entries.len());
    for &entry in entries {
        let h = match entry {
            Entry::Header(_) => HEADER_H,
            Entry::Separator => SEP_H,
            Entry::Item { .. } => ROW_H,
        };
        let rect = Rect::new(PAD_SHADOW + PAD_X, y, MENU_W - PAD_X * 2.0, h);
        out.push((entry, rect));
        y += h;
    }
    let panel_h = y - PAD_SHADOW + PAD_Y;
    let width = MENU_W + PAD_SHADOW * 2.0;
    let height = panel_h + PAD_SHADOW * 2.0;
    Layout {
        width,
        height,
        panel: Rect::new(PAD_SHADOW, PAD_SHADOW, MENU_W, panel_h),
        entries: out,
    }
}

const WM_MOUSELEAVE: u32 = 0x02A3;

struct MenuCanvas {
    entries: Vec<(Entry, Rect)>,
    width: f32,
    height: f32,
    panel: Rect,
    palette: Palette,
    hover: Option<usize>,
    pressed: Option<usize>,
}

impl App for MenuCanvas {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let entries = self.entries.clone();
        let width = self.width;
        let height = self.height;
        let panel = self.panel;
        let pal = self.palette;
        let hover = self.hover;
        let pressed = self.pressed;
        ui.canvas(Sizing::Fixed(width), Sizing::Fixed(height))
            .paint(move |p| {
                // Soft layered drop shadow (4 smooth steps)
                for (expand, dy, radius, alpha) in [
                    (4.0, 5.0, 15.0, 0.25),
                    (2.5, 3.5, 13.5, 0.45),
                    (1.2, 2.0, 12.0, 0.70),
                    (0.4, 1.0, 11.4, 0.90),
                ] {
                    p.rounded(
                        Rect::new(
                            panel.x - expand,
                            panel.y - expand + dy,
                            panel.w + expand * 2.0,
                            panel.h + expand * 2.0,
                        ),
                        radius,
                        pal.shadow_outer.alpha(pal.shadow_outer.a * alpha),
                    );
                }

                // Subtle outer hairline border + main rounded card
                let stroke = 1.0;
                p.rounded(panel, 11.0, pal.border);
                p.rounded(
                    Rect::new(
                        panel.x + stroke,
                        panel.y + stroke,
                        panel.w - stroke * 2.0,
                        panel.h - stroke * 2.0,
                    ),
                    10.0,
                    pal.bg.alpha(pal.bg_alpha),
                );

                for &(entry, rect) in &entries {
                    match entry {
                        Entry::Header(title) => {
                            let font = Font::ui(10.5).weight(cpui::FontWeight::MEDIUM);
                            p.text(font, (rect.x + 10.0, rect.y + 4.0), title, pal.text_muted);
                        }
                        Entry::Separator => {
                            let mid = rect.y + rect.h * 0.5;
                            p.line(
                                (rect.x + 8.0, mid),
                                (rect.x + rect.w - 8.0, mid),
                                1.0,
                                pal.divider,
                            );
                        }
                        Entry::Item {
                            id,
                            icon,
                            label,
                            badge,
                            checked,
                            disabled,
                            danger,
                        } => {
                            let is_hot = !disabled && hover == Some(id);
                            let is_down = !disabled && pressed == Some(id);

                            if is_hot || is_down {
                                let fill = if danger {
                                    pal.danger_soft
                                } else if is_down {
                                    pal.surface_active
                                } else {
                                    pal.surface_hover
                                };
                                p.rounded(rect, 7.0, fill);
                            } else if checked {
                                // Very subtle tint on checked items
                                p.rounded(rect, 7.0, pal.accent_soft.alpha(pal.accent_soft.a * 0.45));
                            }

                            let text_color = if disabled {
                                pal.text_muted.alpha(0.55)
                            } else if danger && is_hot {
                                pal.danger_text
                            } else if danger {
                                pal.danger
                            } else if checked {
                                pal.accent
                            } else {
                                pal.text
                            };

                            let icon_color = if disabled {
                                pal.text_muted.alpha(0.45)
                            } else if danger {
                                pal.danger
                            } else if checked || is_hot {
                                pal.accent
                            } else {
                                pal.text_secondary
                            };

                            // Left icon (vertically centered in row)
                            p.icon(
                                icon,
                                Rect::new(rect.x + 10.0, rect.y + (rect.h - 14.0) * 0.5, 14.0, 14.0),
                                icon_color,
                            );

                            // Main label
                            let label_str = label.format();
                            let font = if checked {
                                Font::ui(12.5).weight(cpui::FontWeight::MEDIUM)
                            } else {
                                Font::ui(12.5)
                            };
                            p.text(
                                font,
                                (rect.x + 31.0, rect.y + (rect.h - 16.0) * 0.5 - 0.5),
                                &label_str,
                                text_color,
                            );

                            // Right indicator: checkmark + optional badge (never colliding)
                            let mut right_edge = rect.x + rect.w - 8.0;
                            if checked {
                                p.icon(
                                    IconName::Check,
                                    Rect::new(
                                        right_edge - 13.0,
                                        rect.y + (rect.h - 13.0) * 0.5,
                                        13.0,
                                        13.0,
                                    ),
                                    pal.accent,
                                );
                                right_edge -= 19.0;
                            }
                            if let Some(b) = badge {
                                let b_text = b.format();
                                let b_font = Font::ui(10.5);
                                let tw = p.measure(b_font, &b_text);
                                let pill_w = tw + 10.0;
                                let pill_h = 17.0;
                                let px = right_edge - pill_w;
                                let py = rect.y + (rect.h - pill_h) * 0.5;
                                let (pill_bg, pill_fg) = if b_text == "进行中" {
                                    (pal.accent_soft, pal.accent)
                                } else {
                                    (pal.surface, pal.text_muted)
                                };
                                p.rounded(Rect::new(px, py, pill_w, pill_h), 5.0, pill_bg);
                                p.text(b_font, (px + 5.0, py + 2.0), &b_text, pill_fg);
                            }
                        }
                    }
                }
            });
    }
}

struct PopupData {
    layout: Layout,
    palette: Palette,
    scale: f32,
    ctx: Context,
    target: Offscreen,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    hover: Option<usize>,
    pressed: Option<usize>,
    result: usize,
    done: bool,
    tracking: bool,
}

impl PopupData {
    fn hit_test(&self, px: i32, py: i32) -> Option<usize> {
        let lx = px as f32 / self.scale;
        let ly = py as f32 / self.scale;
        for &(entry, rect) in &self.layout.entries {
            if let Entry::Item { id, disabled, .. } = entry {
                if !disabled
                    && lx >= rect.x
                    && lx <= rect.x + rect.w
                    && ly >= rect.y
                    && ly <= rect.y + rect.h
                {
                    return Some(id);
                }
            }
        }
        None
    }

    fn selectable_ids(&self) -> Vec<usize> {
        self.layout
            .entries
            .iter()
            .filter_map(|(e, _)| match e {
                Entry::Item {
                    id, disabled: false, ..
                } => Some(*id),
                _ => None,
            })
            .collect()
    }

    fn render(&mut self, hwnd: HWND, pos: Option<(i32, i32)>) {
        let mut app = MenuCanvas {
            entries: self.layout.entries.clone(),
            width: self.layout.width,
            height: self.layout.height,
            panel: self.layout.panel,
            palette: self.palette,
            hover: self.hover,
            pressed: self.pressed,
        };
        self.target.invalidate();
        self.ctx.frame(&mut self.target, &mut app);
        let snap = self.target.snapshot();
        let w = snap.width as i32;
        let h = snap.height as i32;
        unsafe {
            let dst = std::slice::from_raw_parts_mut(self.bits, (w * h) as usize);
            dst.copy_from_slice(&snap.pixels);
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            let pt_dst = pos.map(|(x, y)| POINT { x, y });
            let pt_ptr = pt_dst.as_ref().map_or(null(), |p| p as *const POINT);
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                pt_ptr,
                &SIZE { cx: w, cy: h },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for PopupData {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    unsafe {
        if msg == WM_NCCREATE {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return 1;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupData;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let data = &mut *ptr;
        match msg {
            WM_MOUSEMOVE => {
                if !data.tracking {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    data.tracking = true;
                }
                let x = (lparam as i16) as i32;
                let y = ((lparam >> 16) as i16) as i32;
                let next = data.hit_test(x, y);
                if next != data.hover {
                    data.hover = next;
                    data.render(hwnd, None);
                }
                0
            }
            WM_MOUSELEAVE => {
                data.tracking = false;
                if data.hover.take().is_some() || data.pressed.take().is_some() {
                    data.render(hwnd, None);
                }
                0
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let x = (lparam as i16) as i32;
                let y = ((lparam >> 16) as i16) as i32;
                let hit = data.hit_test(x, y);
                if hit.is_none() && (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN) {
                    data.done = true;
                    return 0;
                }
                data.pressed = hit;
                data.render(hwnd, None);
                0
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let x = (lparam as i16) as i32;
                let y = ((lparam >> 16) as i16) as i32;
                let hit = data.hit_test(x, y);
                let prev = data.pressed.take();
                if let Some(id) = hit {
                    if prev == Some(id) || prev.is_none() {
                        data.result = id;
                        data.done = true;
                        return 0;
                    }
                }
                data.render(hwnd, None);
                0
            }
            WM_SETCURSOR => {
                let cur = if data.hover.is_some() {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                SetCursor(LoadCursorW(null_mut(), cur));
                1
            }
            WM_KEYDOWN => {
                let vk = wparam as u16;
                match vk {
                    VK_ESCAPE => {
                        data.done = true;
                    }
                    VK_RETURN | VK_SPACE => {
                        if let Some(id) = data.hover {
                            data.result = id;
                            data.done = true;
                        }
                    }
                    VK_DOWN | VK_UP => {
                        let ids = data.selectable_ids();
                        if !ids.is_empty() {
                            let next = match data.hover.and_then(|cur| ids.iter().position(|&x| x == cur)) {
                                Some(idx) if vk == VK_DOWN => ids[(idx + 1) % ids.len()],
                                Some(idx) => ids[(idx + ids.len() - 1) % ids.len()],
                                None if vk == VK_DOWN => ids[0],
                                None => *ids.last().unwrap(),
                            };
                            data.hover = Some(next);
                            data.render(hwnd, None);
                        }
                    }
                    _ => (),
                }
                0
            }
            WM_ACTIVATE => {
                if (wparam & 0xffff) == WA_INACTIVE as usize {
                    data.done = true;
                }
                0
            }
            WM_KILLFOCUS | WM_CANCELMODE => {
                data.done = true;
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub fn show(owner: HWND, pt: POINT, state: &MenuState) -> usize {
    unsafe {
        let inst = GetModuleHandleW(null());
        let class = w!("SillyPupPopupMenu");
        let mut wc: WNDCLASSW = zeroed();
        if GetClassInfoW(inst, class, &mut wc) == 0 {
            wc = WNDCLASSW {
                lpfnWndProc: Some(menu_proc),
                hInstance: inst,
                lpszClassName: class,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..zeroed()
            };
            RegisterClassW(&wc);
        }

        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        GetMonitorInfoW(monitor, &mut mi);
        let work = mi.rcWork;

        let dpi = {
            let d = GetDpiForWindow(owner);
            if d > 0 { d } else { 96 }
        };
        let scale = (dpi as f32 / 96.0).clamp(1.0, 3.0);

        let entries = build_entries(state);
        let layout = layout_menu(&entries);
        let palette = Palette::for_dark(state.dark);

        let px_w = (layout.width * scale).ceil() as i32;
        let px_h = (layout.height * scale).ceil() as i32;
        let shadow_px = (PAD_SHADOW * scale).round() as i32;

        // Place menu near cursor, staying inside monitor work area
        let mut x = pt.x - shadow_px;
        let mut y = pt.y - shadow_px;
        if x + px_w - shadow_px > work.right {
            x = pt.x - px_w + shadow_px;
        }
        if y + px_h - shadow_px > work.bottom {
            y = pt.y - px_h + shadow_px;
        }
        x = x.clamp(work.left - shadow_px, (work.right - px_w + shadow_px).max(work.left - shadow_px));
        y = y.clamp(work.top - shadow_px, (work.bottom - px_h + shadow_px).max(work.top - shadow_px));

        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as _,
            biWidth: px_w,
            biHeight: -px_h,
            biPlanes: 1,
            biBitCount: 32,
            ..zeroed()
        };
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dc.is_null() || bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            return 0;
        }
        let old = SelectObject(dc, bmp);

        let target = match Offscreen::new_transparent(layout.width, layout.height, scale) {
            Ok(t) => t.with_threads(1),
            Err(_) => {
                SelectObject(dc, old);
                DeleteObject(bmp);
                DeleteDC(dc);
                return 0;
            }
        };

        let mut data = Box::new(PopupData {
            layout,
            palette,
            scale,
            ctx: Context::new(palette.cpui_theme()),
            target,
            dc,
            bmp,
            old,
            bits: bits.cast(),
            hover: None,
            pressed: None,
            result: 0,
            done: false,
            tracking: false,
        });

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            w!(""),
            WS_POPUP,
            x,
            y,
            px_w,
            px_h,
            owner,
            null_mut(),
            inst,
            (&mut *data as *mut PopupData).cast(),
        );
        if hwnd.is_null() {
            return 0;
        }

        data.render(hwnd, Some((x, y)));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);

        let mut msg: MSG = zeroed();
        while !data.done && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_LBUTTONDOWN
                || msg.message == WM_RBUTTONDOWN
                || msg.message == WM_NCLBUTTONDOWN
                || msg.message == WM_NCRBUTTONDOWN
            {
                if msg.hwnd != hwnd {
                    data.done = true;
                    break;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let result = data.result;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        DestroyWindow(hwnd);
        PostMessageW(owner, WM_NULL, 0, 0);
        result
    }
}

#[test]
fn menu_layout_and_render_both_themes() {
    for dark in [false, true] {
        let st = MenuState {
            top: true,
            hidden: false,
            startup: true,
            minutes: 25,
            running: true,
            theme_mode: if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            dark,
        };
        let entries = build_entries(&st);
        let layout = layout_menu(&entries);
        assert!(layout.width > 200.0 && layout.height > 400.0);
        let palette = Palette::for_dark(dark);
        // Verify menu renders cleanly at 2x DPI too
        let mut target = Offscreen::new_transparent(layout.width, layout.height, 2.0).unwrap();
        let mut ctx = Context::new(palette.cpui_theme());
        let mut app = MenuCanvas {
            entries: layout.entries.clone(),
            width: layout.width,
            height: layout.height,
            panel: layout.panel,
            palette,
            hover: Some(17),
            pressed: None,
        };
        ctx.frame(&mut target, &mut app);
        let snap = target.snapshot();
        // Corner stays transparent (shadow margin)
        assert_eq!(snap.pixels[0] >> 24, 0);
        // Panel interior is nearly opaque
        let cx = (snap.width / 2) as usize;
        let cy = (snap.height / 2) as usize;
        assert!((snap.pixels[cy * snap.width as usize + cx] >> 24) > 220);
    }
}
