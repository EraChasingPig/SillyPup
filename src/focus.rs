use super::*;
use crate::theme::{Palette, apply_dwm_window};
use cpui::{App, Context, Font, IconName, Offscreen, Rect, Sizing, Ui};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::HiDpi::GetDpiForWindow,
};

pub const CUSTOM: u32 = WM_APP + 3;
pub const TIMER: usize = 2;
const DONE: &str = "时间到咯，休息两分钟吧";

#[derive(Default)]
pub struct Clock {
    deadline: Option<SystemTime>,
    notice: Option<Instant>,
}
impl Clock {
    pub fn running(&self) -> bool {
        self.deadline.is_some()
    }
    pub fn start(&mut self, minutes: u32) {
        self.deadline = Some(SystemTime::now() + Duration::from_secs(minutes as u64 * 60));
        self.notice = None;
    }
    pub fn stop(&mut self) {
        *self = Self::default();
    }
    fn remaining(&self, now: SystemTime) -> u64 {
        self.deadline
            .and_then(|end| end.duration_since(now).ok())
            .unwrap_or_default()
            .as_nanos()
            .div_ceil(1_000_000_000) as u64
    }
    pub fn update(&mut self, now: SystemTime) -> bool {
        if self.running() && self.remaining(now) == 0 {
            self.deadline = None;
            self.notice = Some(Instant::now());
            return true;
        }
        if self
            .notice
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(6))
        {
            self.notice = None;
        }
        false
    }
    pub fn active(&self) -> bool {
        self.running() || self.notice.is_some()
    }
}
pub fn minutes(text: &str) -> Option<u32> {
    text.trim().parse().ok().filter(|n| (1..=999).contains(n))
}

// ---------------------------------------------------------------------------
// Modern CPUI-rendered Pomodoro duration dialog
// ---------------------------------------------------------------------------

const DLG_W: f32 = 340.0;
const DLG_H: f32 = 276.0;
const PRESETS: [u32; 4] = [15, 25, 45, 60];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Close,
    Minus,
    Plus,
    Input,
    Preset(u32),
    Cancel,
    Start,
}

fn hit_rect(hit: Hit) -> Rect {
    match hit {
        Hit::Close => Rect::new(DLG_W - 40.0, 14.0, 26.0, 26.0),
        Hit::Minus => Rect::new(22.0, 82.0, 44.0, 48.0),
        Hit::Input => Rect::new(76.0, 74.0, DLG_W - 152.0, 64.0),
        Hit::Plus => Rect::new(DLG_W - 66.0, 82.0, 44.0, 48.0),
        Hit::Preset(m) => {
            let idx = PRESETS.iter().position(|&p| p == m).unwrap_or(0);
            let gap = 8.0;
            let total_w = DLG_W - 44.0;
            let w = (total_w - gap * 3.0) / 4.0;
            Rect::new(22.0 + idx as f32 * (w + gap), 160.0, w, 32.0)
        }
        Hit::Cancel => Rect::new(22.0, DLG_H - 58.0, 100.0, 38.0),
        Hit::Start => Rect::new(132.0, DLG_H - 58.0, DLG_W - 154.0, 38.0),
    }
}

fn all_hits() -> [Hit; 9] {
    [
        Hit::Close,
        Hit::Minus,
        Hit::Plus,
        Hit::Input,
        Hit::Preset(15),
        Hit::Preset(25),
        Hit::Preset(45),
        Hit::Preset(60),
        Hit::Start,
    ]
}

fn hit_test(lx: f32, ly: f32) -> Option<Hit> {
    let cancel = hit_rect(Hit::Cancel);
    if lx >= cancel.x && lx <= cancel.x + cancel.w && ly >= cancel.y && ly <= cancel.y + cancel.h {
        return Some(Hit::Cancel);
    }
    for hit in all_hits() {
        let r = hit_rect(hit);
        if lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h {
            return Some(hit);
        }
    }
    None
}

const WM_MOUSELEAVE: u32 = 0x02A3;

struct PromptCanvas {
    palette: Palette,
    input: String,
    error: Option<&'static str>,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    caret_on: bool,
    focused_input: bool,
}

impl App for PromptCanvas {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let pal = self.palette;
        let input = self.input.clone();
        let error = self.error;
        let hover = self.hover;
        let pressed = self.pressed;
        let caret_on = self.caret_on;
        let focused_input = self.focused_input;
        let current_val = minutes(&input);

        ui.canvas(Sizing::Fixed(DLG_W), Sizing::Fixed(DLG_H))
            .paint(move |p| {
                // Full opaque background with crisp subtle border
                p.rect(Rect::new(0.0, 0.0, DLG_W, DLG_H), pal.border);
                p.rounded(Rect::new(1.0, 1.0, DLG_W - 2.0, DLG_H - 2.0), 13.0, pal.bg);
                p.opaque();

                // Header icon badge
                p.rounded(Rect::new(22.0, 18.0, 28.0, 28.0), 8.0, pal.accent_soft);
                p.icon(
                    IconName::Timer,
                    Rect::new(28.0, 24.0, 16.0, 16.0),
                    pal.accent,
                );

                // Title & subtitle
                p.text(
                    Font::ui(14.5).weight(cpui::FontWeight::SEMIBOLD),
                    (58.0, 14.0),
                    "专注时长",
                    pal.text,
                );
                p.text(
                    Font::ui(11.5),
                    (58.0, 33.0),
                    "设置番茄钟分钟数（1–999）",
                    pal.text_muted,
                );

                let close_r = hit_rect(Hit::Close);
                if hover == Some(Hit::Close) || pressed == Some(Hit::Close) {
                    p.rounded(
                        close_r,
                        7.0,
                        if pressed == Some(Hit::Close) {
                            pal.surface_active
                        } else {
                            pal.surface_hover
                        },
                    );
                }
                let cx = close_r.x + close_r.w * 0.5;
                let cy = close_r.y + close_r.h * 0.5;
                let xc = if hover == Some(Hit::Close) {
                    pal.text
                } else {
                    pal.text_muted
                };
                p.line((cx - 4.5, cy - 4.5), (cx + 4.5, cy + 4.5), 1.5, xc);
                p.line((cx + 4.5, cy - 4.5), (cx - 4.5, cy + 4.5), 1.5, xc);

                // Subtle divider under header
                p.line((22.0, 56.0), (DLG_W - 22.0, 56.0), 1.0, pal.divider);

                // Stepper - / + buttons
                for (hit, icon) in [(Hit::Minus, IconName::Minus), (Hit::Plus, IconName::Plus)] {
                    let r = hit_rect(hit);
                    let is_hot = hover == Some(hit);
                    let is_down = pressed == Some(hit);
                    let bg = if is_down {
                        pal.surface_active
                    } else if is_hot {
                        pal.surface_hover
                    } else {
                        pal.surface
                    };
                    p.rounded(r, 12.0, pal.border);
                    p.rounded(
                        Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0),
                        11.0,
                        bg,
                    );
                    p.icon(
                        icon,
                        Rect::new(r.x + (r.w - 16.0) * 0.5, r.y + (r.h - 16.0) * 0.5, 16.0, 16.0),
                        if is_hot { pal.accent } else { pal.text_secondary },
                    );
                }

                // Central number input box
                let ir = hit_rect(Hit::Input);
                let border_c = if error.is_some() {
                    pal.danger
                } else if focused_input {
                    pal.accent
                } else {
                    pal.border_strong
                };
                p.rounded(ir, 14.0, border_c);
                p.rounded(
                    Rect::new(ir.x + 1.5, ir.y + 1.5, ir.w - 3.0, ir.h - 3.0),
                    12.5,
                    pal.surface,
                );

                // Big centered number text (vertically balanced with unit)
                let num_font = Font::mono(30.0).bold();
                let unit_font = Font::ui(12.0);
                let display_num = if input.is_empty() { " " } else { &input };
                let num_w = p.measure(num_font, display_num);
                let unit_w = p.measure(unit_font, "分钟");
                let total_w = num_w + 6.0 + unit_w;
                let tx = ir.x + (ir.w - total_w) * 0.5;
                let ty = ir.y + 13.0;
                p.text(
                    num_font,
                    (tx, ty),
                    display_num,
                    if error.is_some() {
                        pal.danger
                    } else {
                        pal.text
                    },
                );
                if focused_input && caret_on {
                    let caret_x = if input.is_empty() {
                        ir.x + (ir.w - unit_w) * 0.5 - 4.0
                    } else {
                        tx + num_w + 1.5
                    };
                    p.line((caret_x, ir.y + 16.0), (caret_x, ir.y + 47.0), 2.0, pal.accent);
                }
                p.text(unit_font, (tx + num_w + 6.0, ir.y + 28.0), "分钟", pal.text_muted);

                // Error hint or subtle keyboard hint
                let msg_y = 141.0;
                if let Some(err) = error {
                    let ew = p.measure(Font::ui(11.0), err);
                    p.text(
                        Font::ui(11.0),
                        ((DLG_W - ew) * 0.5, msg_y),
                        err,
                        pal.danger,
                    );
                }

                // Quick preset chips
                for &m in &PRESETS {
                    let r = hit_rect(Hit::Preset(m));
                    let selected = current_val == Some(m);
                    let is_hot = hover == Some(Hit::Preset(m));
                    let is_down = pressed == Some(Hit::Preset(m));
                    let (bg, border, fg) = if selected {
                        (pal.accent_soft, pal.accent, pal.accent)
                    } else if is_down {
                        (pal.surface_active, pal.border_strong, pal.text)
                    } else if is_hot {
                        (pal.surface_hover, pal.border_strong, pal.text)
                    } else {
                        (pal.surface, pal.border, pal.text_secondary)
                    };
                    p.rounded(r, 9.0, border);
                    p.rounded(
                        Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0),
                        8.0,
                        bg,
                    );
                    let label = format!("{m} 分");
                    let lf = if selected {
                        Font::ui(12.0).weight(cpui::FontWeight::SEMIBOLD)
                    } else {
                        Font::ui(12.0)
                    };
                    let lw = p.measure(lf, &label);
                    p.text(lf, (r.x + (r.w - lw) * 0.5, r.y + 7.5), &label, fg);
                }

                // Hint text (only shown when no error so they don't compete)
                if error.is_none() {
                    let hint = "回车开始 · ESC 取消 · 上下键微调";
                    let hf = Font::ui(11.0);
                    let hw = p.measure(hf, hint);
                    p.text(hf, ((DLG_W - hw) * 0.5, 200.0), hint, pal.text_muted);
                }

                // Cancel button
                let cancel_r = hit_rect(Hit::Cancel);
                let c_bg = if pressed == Some(Hit::Cancel) {
                    pal.surface_active
                } else if hover == Some(Hit::Cancel) {
                    pal.surface_hover
                } else {
                    pal.surface
                };
                p.rounded(cancel_r, 10.0, pal.border);
                p.rounded(
                    Rect::new(cancel_r.x + 1.0, cancel_r.y + 1.0, cancel_r.w - 2.0, cancel_r.h - 2.0),
                    9.0,
                    c_bg,
                );
                let cf = Font::ui(13.0).weight(cpui::FontWeight::MEDIUM);
                let cw = p.measure(cf, "取消");
                p.text(cf, (cancel_r.x + (cancel_r.w - cw) * 0.5, cancel_r.y + 10.0), "取消", pal.text_secondary);

                // Primary Start button
                let start_r = hit_rect(Hit::Start);
                let s_bg = if pressed == Some(Hit::Start) {
                    pal.accent_active
                } else if hover == Some(Hit::Start) {
                    pal.accent_hover
                } else {
                    pal.accent
                };
                p.rounded(start_r, 10.0, s_bg);
                let start_label = "开始专注";
                let sf = Font::ui(13.0).weight(cpui::FontWeight::SEMIBOLD);
                let sw = p.measure(sf, start_label);
                let ix = start_r.x + (start_r.w - (sw + 18.0)) * 0.5;
                p.icon(
                    IconName::Play,
                    Rect::new(ix, start_r.y + (start_r.h - 14.0) * 0.5, 14.0, 14.0),
                    pal.accent_text,
                );
                p.text(sf, (ix + 18.0, start_r.y + 9.5), start_label, pal.accent_text);
            });
    }
}

struct PromptData {
    owner: HWND,
    palette: Palette,
    scale: f32,
    ctx: Context,
    target: Offscreen,
    input: String,
    error: Option<&'static str>,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    caret_on: bool,
    focused_input: bool,
    replace_on_type: bool,
    tracking: bool,
}

impl PromptData {
    fn render(&mut self, hwnd: HWND) {
        let mut app = PromptCanvas {
            palette: self.palette,
            input: self.input.clone(),
            error: self.error,
            hover: self.hover,
            pressed: self.pressed,
            caret_on: self.caret_on,
            focused_input: self.focused_input,
        };
        self.target.invalidate();
        self.ctx.frame(&mut self.target, &mut app);
        let snap = self.target.snapshot();
        let w = snap.width as i32;
        let h = snap.height as i32;
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..zeroed()
            };
            let dc = GetDC(hwnd);
            if !dc.is_null() {
                StretchDIBits(
                    dc,
                    0,
                    0,
                    w,
                    h,
                    0,
                    0,
                    w,
                    h,
                    snap.pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                ReleaseDC(hwnd, dc);
            }
        }
    }

    fn adjust(&mut self, delta: i32) {
        let cur = minutes(&self.input).unwrap_or(25) as i32;
        let next = (cur + delta).clamp(1, 999);
        self.input = next.to_string();
        self.error = None;
        self.replace_on_type = false;
    }

    fn submit(&mut self, hwnd: HWND) -> bool {
        if let Some(value) = minutes(&self.input) {
            unsafe {
                PostMessageW(self.owner, CUSTOM, value as usize, 0);
                DestroyWindow(hwnd);
            }
            true
        } else {
            self.error = Some("请输入 1–999 的整数");
            self.focused_input = true;
            self.caret_on = true;
            self.replace_on_type = true;
            self.render(hwnd);
            false
        }
    }

    fn apply_theme(&mut self, hwnd: HWND, dark: bool) {
        self.palette = Palette::for_dark(dark);
        self.ctx.set_theme(self.palette.cpui_theme());
        apply_dwm_window(hwnd, dark);
        self.render(hwnd);
    }
}

pub const MSG_SET_THEME: u32 = WM_APP + 10;

unsafe extern "system" fn prompt_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    unsafe {
        if msg == WM_NCCREATE {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return 1;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PromptData;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let data = &mut *ptr;
        match msg {
            WM_PAINT => {
                let mut ps = zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                data.render(hwnd);
                0
            }
            WM_TIMER => {
                data.caret_on = !data.caret_on;
                data.render(hwnd);
                0
            }
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: (lparam as i16) as i32,
                    y: ((lparam >> 16) as i16) as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let lx = pt.x as f32 / data.scale;
                let ly = pt.y as f32 / data.scale;
                if ly < 56.0 && hit_test(lx, ly).is_none() {
                    return HTCAPTION as isize;
                }
                HTCLIENT as isize
            }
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
                let lx = ((lparam as i16) as i32) as f32 / data.scale;
                let ly = (((lparam >> 16) as i16) as i32) as f32 / data.scale;
                let next = hit_test(lx, ly);
                if next != data.hover {
                    data.hover = next;
                    data.render(hwnd);
                }
                0
            }
            WM_MOUSELEAVE => {
                data.tracking = false;
                if data.hover.take().is_some() || data.pressed.take().is_some() {
                    data.render(hwnd);
                }
                0
            }
            WM_SETCURSOR => {
                let cur = match data.hover {
                    Some(Hit::Input) => IDC_IBEAM,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                };
                SetCursor(LoadCursorW(null_mut(), cur));
                1
            }
            WM_LBUTTONDOWN => {
                let lx = ((lparam as i16) as i32) as f32 / data.scale;
                let ly = (((lparam >> 16) as i16) as i32) as f32 / data.scale;
                let hit = hit_test(lx, ly);
                data.pressed = hit;
                data.focused_input = matches!(hit, Some(Hit::Input) | None);
                if hit == Some(Hit::Input) {
                    data.caret_on = true;
                }
                SetFocus(hwnd);
                data.render(hwnd);
                0
            }
            WM_LBUTTONUP => {
                let lx = ((lparam as i16) as i32) as f32 / data.scale;
                let ly = (((lparam >> 16) as i16) as i32) as f32 / data.scale;
                let hit = hit_test(lx, ly);
                let prev = data.pressed.take();
                if hit.is_some() && hit == prev {
                    match hit.unwrap() {
                        Hit::Close | Hit::Cancel => {
                            DestroyWindow(hwnd);
                            return 0;
                        }
                        Hit::Minus => {
                            data.adjust(-5);
                            data.render(hwnd);
                            return 0;
                        }
                        Hit::Plus => {
                            data.adjust(5);
                            data.render(hwnd);
                            return 0;
                        }
                        Hit::Preset(m) => {
                            data.input = m.to_string();
                            data.error = None;
                            data.replace_on_type = false;
                            data.render(hwnd);
                            return 0;
                        }
                        Hit::Start => {
                            data.submit(hwnd);
                            return 0;
                        }
                        Hit::Input => {
                            data.focused_input = true;
                            data.caret_on = true;
                        }
                    }
                }
                data.render(hwnd);
                0
            }
            WM_CHAR => {
                let ch = char::from_u32(wparam as u32);
                match ch {
                    Some(c) if c.is_ascii_digit() => {
                        if data.replace_on_type {
                            data.input.clear();
                            data.replace_on_type = false;
                        }
                        if data.input.len() < 3 {
                            if data.input == "0" {
                                data.input.clear();
                            }
                            data.input.push(c);
                            data.error = None;
                            data.caret_on = true;
                            data.render(hwnd);
                        }
                    }
                    Some('\x08') => {
                        // Backspace
                        if data.replace_on_type {
                            data.input.clear();
                            data.replace_on_type = false;
                        } else {
                            data.input.pop();
                        }
                        data.error = None;
                        data.caret_on = true;
                        data.render(hwnd);
                    }
                    Some('\r') => {
                        data.submit(hwnd);
                    }
                    Some('\x1b') => {
                        DestroyWindow(hwnd);
                    }
                    _ => (),
                }
                0
            }
            WM_KEYDOWN => {
                match wparam as u16 {
                    VK_UP => {
                        data.adjust(1);
                        data.render(hwnd);
                    }
                    VK_DOWN => {
                        data.adjust(-1);
                        data.render(hwnd);
                    }
                    VK_ESCAPE => {
                        DestroyWindow(hwnd);
                    }
                    VK_RETURN => {
                        data.submit(hwnd);
                    }
                    _ => (),
                }
                0
            }
            MSG_SET_THEME => {
                data.apply_theme(hwnd, wparam != 0);
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, 1);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub fn prompt(owner: HWND, current_minutes: u32, dark: bool) -> HWND {
    unsafe {
        let inst = GetModuleHandleW(null());
        let class = w!("SillyPupFocusPrompt");
        let mut wc: WNDCLASSW = zeroed();
        if GetClassInfoW(inst, class, &mut wc) == 0 {
            wc = WNDCLASSW {
                lpfnWndProc: Some(prompt_proc),
                hInstance: inst,
                hIcon: LoadIconW(inst, 1 as *const u16),
                lpszClassName: class,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..zeroed()
            };
            RegisterClassW(&wc);
        }

        let dpi = {
            let d = GetDpiForWindow(owner);
            if d > 0 { d } else { 96 }
        };
        let scale = (dpi as f32 / 96.0).clamp(1.0, 3.0);
        let px_w = (DLG_W * scale).ceil() as i32;
        let px_h = (DLG_H * scale).ceil() as i32;

        // Center on owner monitor work area
        let mut pt = POINT { x: 0, y: 0 };
        let mut wr: RECT = zeroed();
        if GetWindowRect(owner, &mut wr) != 0 {
            pt.x = (wr.left + wr.right) / 2;
            pt.y = (wr.top + wr.bottom) / 2;
        }
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        GetMonitorInfoW(mon, &mut mi);
        let area = mi.rcWork;
        let x = area.left + (area.right - area.left - px_w) / 2;
        let y = area.top + (area.bottom - area.top - px_h) / 2;

        let palette = Palette::for_dark(dark);
        let target = Offscreen::new(DLG_W, DLG_H, scale)
            .expect("offscreen init")
            .with_threads(1);
        let data = Box::new(PromptData {
            owner,
            palette,
            scale,
            ctx: Context::new(palette.cpui_theme()),
            target,
            input: current_minutes.to_string(),
            error: None,
            hover: None,
            pressed: None,
            caret_on: true,
            focused_input: true,
            replace_on_type: true,
            tracking: false,
        });

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            w!("番茄钟 · 自定义时长"),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            px_w,
            px_h,
            owner,
            null_mut(),
            inst,
            Box::into_raw(data).cast(),
        );
        if !hwnd.is_null() {
            apply_dwm_window(hwnd, dark);
            SetWindowRgn(
                hwnd,
                CreateRoundRectRgn(0, 0, px_w + 1, px_h + 1, (14.0 * scale) as i32 * 2, (14.0 * scale) as i32 * 2),
                1,
            );
            SetTimer(hwnd, 1, 530, None);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            InvalidateRect(hwnd, null(), 0);
        }
        hwnd
    }
}

// ---------------------------------------------------------------------------
// Countdown / Done bubble (theme-aware)
// ---------------------------------------------------------------------------

pub struct Label {
    h: HWND,
    seconds: Option<u64>,
    pos: Option<(i32, i32, bool)>,
    dark: bool,
    done: bool,
}
impl Label {
    pub fn new(dark: bool) -> Self {
        unsafe {
            let inst = GetModuleHandleW(null());
            let class = w!("SillyPupClock");
            let mut wc: WNDCLASSW = zeroed();
            if GetClassInfoW(inst, class, &mut wc) == 0 {
                wc = WNDCLASSW {
                    lpfnWndProc: Some(paint),
                    hInstance: inst,
                    lpszClassName: class,
                    ..zeroed()
                };
                RegisterClassW(&wc);
            }
            let h = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                inst,
                null(),
            );
            SetWindowLongPtrW(h, GWLP_USERDATA, if dark { 1 } else { 0 });
            SetLayeredWindowAttributes(h, 0, 244, LWA_ALPHA);
            Self {
                h,
                seconds: None,
                pos: None,
                dark,
                done: false,
            }
        }
    }
    pub fn set_dark(&mut self, dark: bool) {
        if self.dark != dark {
            self.dark = dark;
            unsafe {
                let flags = (if dark { 1 } else { 0 }) | (if self.done { 2 } else { 0 });
                SetWindowLongPtrW(self.h, GWLP_USERDATA, flags);
                InvalidateRect(self.h, null(), 0);
            }
        }
    }
    pub fn sync(&mut self, clock: &Clock, pet: &Pet, area: &RECT, hidden: bool, top: bool) {
        unsafe {
            if !clock.active() || (hidden && clock.running()) {
                if self.pos.take().is_some() {
                    ShowWindow(self.h, SW_HIDE);
                    self.seconds = None;
                }
                return;
            }
            let sec = clock
                .remaining(SystemTime::now())
                .max(clock.running() as u64);
            let done = !clock.running();
            let width = if done { 248 } else { 96 };
            let height = if done { 40 } else { 30 };
            let x =
                (pet.x + (pet.n - width) / 2).clamp(area.left, (area.right - width).max(area.left));
            let y = if done {
                (pet.y - height - 6).max(area.top)
            } else {
                pet.y + pet.n / 12
            };
            let pos = (x, y, done || top);
            let changed = self.seconds != Some(sec) || self.done != done;
            if changed {
                self.done = done;
                let flags = (if self.dark { 1 } else { 0 }) | (if done { 2 } else { 0 });
                SetWindowLongPtrW(self.h, GWLP_USERDATA, flags);
                let text = if done {
                    DONE.to_string()
                } else {
                    format!("{}:{:02}", sec / 60, sec % 60)
                };
                SetWindowTextW(self.h, wide(&text).as_ptr());
                self.seconds = Some(sec);
            }
            if self.pos != Some(pos) || changed {
                SetWindowPos(
                    self.h,
                    if pos.2 { HWND_TOPMOST } else { HWND_NOTOPMOST },
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                if changed {
                    SetWindowRgn(
                        self.h,
                        CreateRoundRectRgn(0, 0, width + 1, height + 1, height, height),
                        1,
                    );
                    InvalidateRect(self.h, null(), 0);
                }
                self.pos = Some(pos);
            }
        }
    }
}
impl Drop for Label {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.h);
        }
    }
}
unsafe extern "system" fn paint(h: HWND, msg: u32, a: usize, b: isize) -> isize {
    unsafe {
        if msg != WM_PAINT {
            return DefWindowProcW(h, msg, a, b);
        }
        let flags = GetWindowLongPtrW(h, GWLP_USERDATA);
        let dark = (flags & 1) != 0;
        let done = (flags & 2) != 0;
        let pal = Palette::for_dark(dark);
        let mut ps = zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut rect = zeroed();
        GetClientRect(h, &mut rect);
        let bg_color = if done {
            pal.bubble_done_bg
        } else {
            pal.bubble_bg
        };
        let fg_color = if done {
            pal.bubble_done_text
        } else {
            pal.bubble_text
        };
        let bg = CreateSolidBrush(bg_color);
        FillRect(dc, &rect, bg);
        DeleteObject(bg);
        let pen = CreatePen(PS_SOLID, 1, pal.bubble_border);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let h_px = rect.bottom - rect.top;
        RoundRect(dc, 0, 0, rect.right, rect.bottom, h_px, h_px);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen);
        let mut text = [0u16; 64];
        let len = GetWindowTextW(h, text.as_mut_ptr(), 64);
        let font = CreateFontW(
            if done { -16 } else { -18 },
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            if done {
                w!("Microsoft YaHei UI")
            } else {
                w!("Consolas")
            },
        );
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, fg_color);
        DrawTextW(
            dc,
            text.as_ptr(),
            len,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dc, old);
        DeleteObject(font);
        EndPaint(h, &ps);
        0
    }
}

#[test]
fn deadlines_and_restart() {
    assert_eq!(minutes("999"), Some(999));
    assert_eq!(minutes("1"), Some(1));
    for s in ["0", "1000", "-1", "", "2.5"] {
        assert_eq!(minutes(s), None);
    }
    let mut c = Clock::default();
    c.start(1);
    let end = c.deadline.unwrap();
    assert_eq!(c.remaining(end - Duration::from_millis(1)), 1);
    c.start(25);
    assert!(!c.update(end));
    assert!(c.update(end + Duration::from_secs(3600)));
    assert!(!c.update(end));
    c.notice = Some(Instant::now() - Duration::from_secs(7));
    c.update(end);
    assert!(!c.active());
    c.start(1);
    c.stop();
    assert!(!c.update(end + Duration::from_secs(10)));
    assert!(!c.active());
}

#[test]
fn native_prompt() {
    unsafe {
        let owner = CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        let d = prompt(owner, 25, false);
        assert!(!d.is_null());
        // Switch theme while open
        SendMessageW(d, MSG_SET_THEME, 1, 0);
        // Backspace clears, type "1", enter submits
        SendMessageW(d, WM_CHAR, 0x08, 0);
        SendMessageW(d, WM_CHAR, b'0' as usize, 0);
        SendMessageW(d, WM_CHAR, b'\r' as usize, 0);
        assert_ne!(IsWindow(d), 0); // "0" rejected
        SendMessageW(d, WM_CHAR, b'1' as usize, 0);
        SendMessageW(d, WM_CHAR, b'\r' as usize, 0);
        let mut m: MSG = zeroed();
        assert_ne!(PeekMessageW(&mut m, owner, CUSTOM, CUSTOM, PM_REMOVE), 0);
        assert_eq!(m.wParam, 1);
        DestroyWindow(owner);
    }
}
