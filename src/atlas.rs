use cpui::Bitmap;
#[cfg(not(feature = "lite"))]
use miniz_oxide::inflate::decompress_slice_iter_to_slice;
use windows_sys::Win32::System::LibraryLoader::*;
include!(concat!(env!("OUT_DIR"), "/index.rs"));

fn resource(id: usize) -> &'static [u8] {
    // The executable's RCDATA stays mapped for the process lifetime.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let info = FindResourceW(module, id as _, 10 as *const u16);
        assert!(!info.is_null());
        let size = SizeofResource(module, info);
        let data = LockResource(LoadResource(module, info));
        assert!(!data.is_null() && size > 0);
        std::slice::from_raw_parts(data.cast(), size as usize)
    }
}

#[derive(Default)]
pub struct Atlas {
    name: &'static str,
    data: &'static [u8],
    last: Option<(usize, Bitmap)>,
}
impl Atlas {
    pub fn frame(&mut self, name: &'static str, index: usize) -> Bitmap {
        if name != self.name {
            let &(_, id, count) = CLIPS.iter().find(|c| c.0 == name).unwrap();
            assert_eq!(count, crate::clips::timing(name).0);
            self.data = resource(id);
            self.name = name;
            self.last = None;
        }
        let key = index / INTERVAL * INTERVAL;
        let mut start = key;
        if let Some((i, image)) = &self.last {
            if *i == index {
                return image.clone();
            }
            if (key..index).contains(i) {
                start = i + 1;
            }
        }
        let offset =
            |i: usize| u32::from_le_bytes(self.data[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        for i in start..=index {
            let block = &self.data[offset(i)..offset(i + 1)];
            #[cfg(feature = "lite")]
            let image = {
                let mut decoder =
                    image_webp::WebPDecoder::new(std::io::Cursor::new(block)).unwrap();
                let (w, h) = decoder.dimensions();
                assert!(decoder.has_alpha());
                let mut pixels = vec![0; (w * h * 4) as usize];
                decoder.read_image(&mut pixels).unwrap();
                Bitmap::from_rgba(w as _, h as _, pixels).unwrap()
            };
            #[cfg(not(feature = "lite"))]
            let image = {
                let mut pixels = vec![0; 300 * 300 * 4];
                let n = decompress_slice_iter_to_slice(
                    &mut pixels,
                    std::iter::once(block),
                    true,
                    false,
                )
                .unwrap();
                assert_eq!(n, pixels.len());
                if i != key {
                    let prev = self.last.as_ref().unwrap().1.rgba();
                    for (p, old) in pixels.iter_mut().zip(prev) {
                        *p = p.wrapping_add(*old);
                    }
                }
                Bitmap::from_rgba(300, 300, pixels).unwrap()
            };
            self.last = Some((i, image));
        }
        self.last.as_ref().unwrap().1.clone()
    }
}

#[test]
fn compare_frames() {
    use std::time::{Duration, Instant};
    let mut atlas = Atlas::default();
    let (mut old, mut new) = (Duration::ZERO, Duration::ZERO);
    for &(name, _, count) in CLIPS {
        for i in (0..count).chain([count - 1, 0, count / 2]) {
            let path = format!("src/renderer/src/assets/frames/{name}/{name}_{i:03}.png");
            let t = Instant::now();
            let expected = Bitmap::from_png(&std::fs::read(&path).unwrap()).unwrap();
            old += t.elapsed();
            let t = Instant::now();
            let actual = atlas.frame(name, i);
            new += t.elapsed();
            #[cfg(feature = "lite")]
            {
                let side = if cfg!(feature = "lite-hd") { 300 } else { 192 };
                assert_eq!(actual.rgba().len(), side * side * 4);
                let coverage = |img: &Bitmap| {
                    img.rgba().chunks_exact(4).map(|p| p[3] as f64).sum::<f64>()
                        / (img.rgba().len() as f64 * 63.75)
                };
                assert!(
                    (coverage(&actual) - coverage(&expected)).abs() < 0.01,
                    "{path}"
                );
            }
            #[cfg(not(feature = "lite"))]
            assert!(actual == expected, "{path}");
        }
    }
    println!("PNG read+decode {old:?}, atlas {new:?}");
}
