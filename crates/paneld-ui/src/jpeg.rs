//! JPEG decoding for video frames (ADR 0026), on libjpeg-turbo through
//! the small C layer in `lvgl-sys/csrc/paneld_jpeg.c`.
//!
//! Touches no LVGL object: a [`Decoder`] runs on a video source's own
//! thread and hands finished [`Frame`]s to the UI thread.

use std::ffi::CStr;

use lvgl_sys as sys;

/// How the decoded pixels are laid out (LVGL's names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 4 bytes a pixel: B, G, R, 0xFF in memory.
    Xrgb8888,
    /// 2 bytes a pixel, little-endian, R in the top 5 bits.
    Rgb565,
}

impl PixelFormat {
    pub fn bytes(self) -> usize {
        match self {
            PixelFormat::Xrgb8888 => 4,
            PixelFormat::Rgb565 => 2,
        }
    }
}

/// A decoded picture: `height` rows of `width * format.bytes()` bytes,
/// no padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub data: Vec<u8>,
}

/// One libjpeg decompressor, reused frame after frame.
pub struct Decoder {
    raw: *mut sys::paneld_jpeg,
}

// SAFETY: the decoder holds only its own libjpeg state (no LVGL, no
// thread-local), and `&mut self` on every call keeps it to one thread
// at a time.
unsafe impl Send for Decoder {}

impl Decoder {
    /// None when out of memory.
    pub fn new() -> Option<Decoder> {
        let raw = unsafe { sys::paneld_jpeg_new() };
        (!raw.is_null()).then_some(Decoder { raw })
    }

    /// Decode `jpeg` into `format`, at the DCT scale `eighths` picks
    /// from its full size (1, 2, 4 or 8 eighths: see [`eighths_to_cover`]).
    /// A picture that would decode to more than `max_pixels` is refused
    /// before any pixel is decoded. `out` is reused: its buffer is
    /// resized, not reallocated, while the size holds. Returns the
    /// picture's full size.
    pub fn decode_into(
        &mut self,
        jpeg: &[u8],
        eighths: impl FnOnce(u32, u32) -> u32,
        format: PixelFormat,
        max_pixels: u64,
        out: &mut Frame,
    ) -> Result<(u32, u32), String> {
        // Whatever happens below, `out` is empty or a whole picture.
        let r = self.decode_raw(jpeg, eighths, format, max_pixels, out);
        if r.is_err() {
            out.width = 0;
            out.height = 0;
            out.data.clear();
        }
        r
    }

    fn decode_raw(
        &mut self,
        jpeg: &[u8],
        eighths: impl FnOnce(u32, u32) -> u32,
        format: PixelFormat,
        max_pixels: u64,
        out: &mut Frame,
    ) -> Result<(u32, u32), String> {
        let fmt = match format {
            PixelFormat::Xrgb8888 => sys::PANELD_JPEG_XRGB8888,
            PixelFormat::Rgb565 => sys::PANELD_JPEG_RGB565,
        } as i32;
        let (mut fw, mut fh) = (0u32, 0u32);
        // SAFETY: `jpeg` outlives every call below (finish or abort
        // happens before this function returns).
        if unsafe { sys::paneld_jpeg_header(self.raw, jpeg.as_ptr(), jpeg.len(), &mut fw, &mut fh) } != 0 {
            return Err(self.error());
        }
        let n = match eighths(fw, fh) {
            0 | 1 => 1,
            2 => 2,
            3 | 4 => 4,
            _ => 8,
        };
        let (mut w, mut h) = (0u32, 0u32);
        if unsafe { sys::paneld_jpeg_scale(self.raw, n, fmt, &mut w, &mut h) } != 0 {
            return Err(self.error());
        }
        let stride = (w as usize).checked_mul(format.bytes());
        let size = stride.and_then(|s| s.checked_mul(h as usize));
        let (Some(stride), Some(size)) = (stride, size) else {
            unsafe { sys::paneld_jpeg_abort(self.raw) };
            return Err(format!("{w}x{h} is too large to show"));
        };
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > max_pixels {
            unsafe { sys::paneld_jpeg_abort(self.raw) };
            return Err(format!("{w}x{h} (of {fw}x{fh}) is too large to show"));
        }
        out.data.resize(size, 0);
        // SAFETY: `out.data` holds `h` rows of `stride` bytes.
        if unsafe { sys::paneld_jpeg_finish(self.raw, out.data.as_mut_ptr(), stride) } != 0 {
            return Err(self.error());
        }
        out.width = w;
        out.height = h;
        out.format = format;
        Ok((fw, fh))
    }

    /// [`Decoder::decode_into`] into a new frame, at the smallest scale
    /// that still covers `want` (`(0, 0)`: full size).
    pub fn decode(&mut self, jpeg: &[u8], want: (u32, u32), format: PixelFormat, max_pixels: u64) -> Result<Frame, String> {
        let mut f = Frame { width: 0, height: 0, format, data: Vec::new() };
        self.decode_into(jpeg, |w, h| eighths_to_cover((w, h), want), format, max_pixels, &mut f)?;
        Ok(f)
    }

    fn error(&self) -> String {
        // SAFETY: a NUL-terminated buffer inside the decoder.
        unsafe { CStr::from_ptr(sys::paneld_jpeg_error(self.raw)) }.to_string_lossy().into_owned()
    }
}

/// The smallest of 1, 2, 4 and 8 eighths at which a `full` picture
/// still covers `want` on both sides (`(0, 0)`: 8, full size). The
/// other eighths have no fast inverse DCT: on the Pi they decode slower
/// than full size.
pub fn eighths_to_cover(full: (u32, u32), want: (u32, u32)) -> u32 {
    if want.0 == 0 || want.1 == 0 {
        return 8;
    }
    for n in [1u64, 2, 4] {
        let w = (u64::from(full.0) * n).div_ceil(8);
        let h = (u64::from(full.1) * n).div_ceil(8);
        if w >= u64::from(want.0) && h >= u64::from(want.1) {
            return n as u32;
        }
    }
    8
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { sys::paneld_jpeg_free(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/libjpeg-turbo/testimages/testorig.jpg");
        std::fs::read(p).expect("vendor/libjpeg-turbo/testimages/testorig.jpg")
    }

    #[test]
    fn decodes_full_size_xrgb() {
        let mut d = Decoder::new().unwrap();
        let f = d.decode(&sample(), (0, 0), PixelFormat::Xrgb8888, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (227, 149));
        assert_eq!(f.data.len(), 227 * 149 * 4);
        // X is opaque everywhere and the picture is not flat.
        assert!(f.data.chunks(4).all(|p| p[3] == 0xFF));
        assert!(f.data.chunks(4).any(|p| p[0] != f.data[0]));
    }

    #[test]
    fn scales_to_the_smallest_cover() {
        let mut d = Decoder::new().unwrap();
        let jpeg = sample();
        // 227x149: 1/2 is 114x75, the smallest still covering 100x70.
        let f = d.decode(&jpeg, (100, 70), PixelFormat::Rgb565, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (114, 75));
        assert_eq!(f.data.len(), 114 * 75 * 2);
        // 3/8 (86x56) would cover 80x50, but only 1/8, 1/4, 1/2, 1 are
        // used: 1/2.
        let f = d.decode(&jpeg, (80, 50), PixelFormat::Rgb565, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (114, 75));
        // 1/4: 57x38.
        let f = d.decode(&jpeg, (57, 38), PixelFormat::Rgb565, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (57, 38));
        // Tiny box: 1/8.
        let f = d.decode(&jpeg, (1, 1), PixelFormat::Rgb565, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (29, 19));
        // Larger than the picture: full size, never upscaled.
        let f = d.decode(&jpeg, (800, 480), PixelFormat::Rgb565, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (227, 149));
    }

    #[test]
    fn refuses_too_many_pixels() {
        let mut d = Decoder::new().unwrap();
        let e = d.decode(&sample(), (0, 0), PixelFormat::Xrgb8888, 1000).unwrap_err();
        assert!(e.contains("too large"), "{e}");
        // A failed decode leaves the frame empty, never a size that does
        // not match its pixels.
        let mut f = d.decode(&sample(), (0, 0), PixelFormat::Xrgb8888, u64::MAX).unwrap();
        assert!(d.decode_into(b"junk", |_, _| 8, PixelFormat::Xrgb8888, u64::MAX, &mut f).is_err());
        assert_eq!((f.width, f.height, f.data.len()), (0, 0, 0));
        // The decoder is still usable.
        assert!(d.decode(&sample(), (0, 0), PixelFormat::Xrgb8888, u64::MAX).is_ok());
    }

    #[test]
    fn bad_data_is_an_error_not_a_crash() {
        let mut d = Decoder::new().unwrap();
        assert!(d.decode(b"", (0, 0), PixelFormat::Xrgb8888, u64::MAX).is_err());
        assert!(d.decode(b"not a jpeg at all", (0, 0), PixelFormat::Xrgb8888, u64::MAX).is_err());
        // Cut off halfway: an error (libjpeg would show the rest gray).
        let jpeg = sample();
        assert!(d.decode(&jpeg[..jpeg.len() / 2], (0, 0), PixelFormat::Xrgb8888, u64::MAX).is_err());
        let _ = d.decode(&jpeg[..40], (0, 0), PixelFormat::Xrgb8888, u64::MAX);
        // Garbage after a valid header.
        let mut broken = jpeg.clone();
        for b in broken.iter_mut().skip(700).take(2000) {
            *b ^= 0x5A;
        }
        let _ = d.decode(&broken, (0, 0), PixelFormat::Xrgb8888, u64::MAX);
        assert!(d.decode(&jpeg, (0, 0), PixelFormat::Xrgb8888, u64::MAX).is_ok());
    }

    #[test]
    fn arithmetic_coding_is_refused() {
        // Built without arithmetic decoding: an error, not a crash.
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/libjpeg-turbo/testimages/testimgari.jpg");
        let jpeg = std::fs::read(p).unwrap();
        let mut d = Decoder::new().unwrap();
        assert!(d.decode(&jpeg, (0, 0), PixelFormat::Xrgb8888, u64::MAX).is_err());
    }

    #[test]
    fn twelve_bit_is_refused() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/libjpeg-turbo/testimages/monkey12.jpg");
        let jpeg = std::fs::read(p).unwrap();
        let mut d = Decoder::new().unwrap();
        let e = d.decode(&jpeg, (0, 0), PixelFormat::Xrgb8888, u64::MAX).unwrap_err();
        assert!(e.contains("12-bit"), "{e}");
    }

    /// `PANELD_JPEG_BENCH=<file.jpg> cargo test -p paneld-ui --release
    /// jpeg::tests::bench -- --ignored --nocapture`: decode time per
    /// frame at full size and at the scales a 400x240 block picks.
    #[test]
    #[ignore]
    fn bench() {
        let path = std::env::var("PANELD_JPEG_BENCH").expect("PANELD_JPEG_BENCH=<file.jpg>");
        let jpeg = std::fs::read(path).unwrap();
        let mut d = Decoder::new().unwrap();
        let mut f = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
        for (want, format) in [
            ((0, 0), PixelFormat::Xrgb8888),
            ((400, 240), PixelFormat::Xrgb8888),
            ((320, 180), PixelFormat::Xrgb8888),
            ((160, 90), PixelFormat::Xrgb8888),
            ((0, 0), PixelFormat::Rgb565),
        ] {
            let n = 200;
            let t = std::time::Instant::now();
            for _ in 0..n {
                d.decode_into(&jpeg, |w, h| eighths_to_cover((w, h), want), format, u64::MAX, &mut f).unwrap();
            }
            let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
            println!("{}x{} {format:?}: {ms:.2} ms/frame", f.width, f.height);
        }
        // Fitting the full-size picture to the boxes of a 800x480 screen.
        use crate::video::{fit_frame, Fit, Target, Want};
        d.decode_into(&jpeg, |_, _| 8, PixelFormat::Xrgb8888, u64::MAX, &mut f).unwrap();
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
        for (w, h, fit) in [(776, 348, Fit::Contain), (776, 348, Fit::Cover), (400, 240, Fit::Cover)] {
            let n = 200;
            let t = std::time::Instant::now();
            for _ in 0..n {
                fit_frame(&f, Some(Target::Exact(Want { width: w, height: h, fit })), &mut out);
            }
            let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
            println!("fit {}x{} into {w}x{h} {fit:?} -> {}x{}: {ms:.2} ms/frame", f.width, f.height, out.width, out.height);
        }
    }

    #[test]
    fn colors_land_where_lvgl_reads_them() {
        // A solid red picture: B, G, R, X in XRGB8888; 0xF800 in RGB565.
        let red = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/red.jpg")).unwrap();
        let mut d = Decoder::new().unwrap();
        let f = d.decode(&red, (0, 0), PixelFormat::Xrgb8888, u64::MAX).unwrap();
        let p = &f.data[(f.data.len() / 8) & !3..][..4];
        assert!(p[0] < 16 && p[1] < 16 && p[2] > 240 && p[3] == 0xFF, "{p:?}");
        let f = d.decode(&red, (0, 0), PixelFormat::Rgb565, u64::MAX).unwrap();
        let mid = (f.data.len() / 2) & !1;
        let v = u16::from_le_bytes([f.data[mid], f.data[mid + 1]]);
        assert!(v >> 11 >= 30 && (v >> 5) & 0x3F <= 2 && v & 0x1F <= 1, "{v:#06x}");
    }

    #[test]
    fn grayscale_progressive_and_lossless() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
        let mut d = Decoder::new().unwrap();
        for (f, ok) in [("gray.jpg", true), ("progressive.jpg", true), ("lossless.jpg", false)] {
            let j = std::fs::read(format!("{dir}/{f}")).unwrap();
            for fmt in [PixelFormat::Xrgb8888, PixelFormat::Rgb565] {
                assert_eq!(d.decode(&j, (0, 0), fmt, u64::MAX).is_ok(), ok, "{f} {fmt:?}");
            }
        }
    }

    #[test]
    fn decoders_run_on_other_threads() {
        let jpeg = sample();
        let mut d = Decoder::new().unwrap();
        let f = std::thread::spawn(move || d.decode(&jpeg, (0, 0), PixelFormat::Rgb565, u64::MAX).unwrap()).join().unwrap();
        assert_eq!(f.width, 227);
    }
}
