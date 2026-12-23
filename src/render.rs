use cpui::{App, Bitmap, Context, Offscreen, Theme, Ui};
use std::{mem::*, ptr::*};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
struct Sprite(Bitmap, i32);
impl App for Sprite {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.image(&self.0).size(self.1, self.1);
    }
}
pub struct Surface {
    ctx: Context,
    target: Offscreen,
    n: i32,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
}
impl Surface {
    pub fn new(n: i32) -> Self {
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: n,
                biHeight: -n,
                biPlanes: 1,
                biBitCount: 32,
                ..zeroed()
            };
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null() && !dc.is_null() && !bits.is_null());
            let old = SelectObject(dc, bmp);
            Self {
                ctx: Context::new(Theme::dark()),
                target: Offscreen::new_transparent(n as _, n as _, 1.)
                    .unwrap()
                    .with_threads(1),
                n,
                dc,
                bmp,
                old,
                bits: bits.cast(),
            }
        }
    }
    pub fn draw(&mut self, bytes: &[u8], mirror: bool) -> bool {
        let Ok(img) = Bitmap::from_png(bytes) else {
            return false;
        };
        self.draw_frame(img, mirror);
        true
    }
    pub fn draw_frame(&mut self, img: Bitmap, mirror: bool) {
        self.ctx.frame(&mut self.target, &mut Sprite(img, self.n));
        let pixels = &self.target.snapshot().pixels;
        // Both CPUI and UpdateLayeredWindow use premultiplied ARGB words.
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.n * self.n) as usize) };
        dst.copy_from_slice(pixels);
        if mirror {
            for row in dst.chunks_exact_mut(self.n as usize) {
                row.reverse()
            }
        }
    }
    pub fn present(&self, w: HWND, x: i32, y: i32) {
        unsafe {
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            let ok = UpdateLayeredWindow(
                w,
                null_mut(),
                &POINT { x, y },
                &SIZE {
                    cx: self.n,
                    cy: self.n,
                },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            );
            debug_assert_ne!(ok, 0);
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
#[test]
fn transparent_frames() {
    let mut s = Surface::new(300);
    for i in 0..2 {
        assert!(
            s.draw(
                &std::fs::read(format!(
                    "src/renderer/src/assets/frames/idle_breath/idle_breath_{i:03}.png"
                ))
                .unwrap(),
                false
            )
        );
        let p = &s.target.snapshot().pixels;
        assert_eq!(p[0], 0);
        assert!(p[45150] >> 24 > 200);
    }
}
