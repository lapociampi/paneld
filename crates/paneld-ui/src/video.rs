//! Video (ADR 0026): what a video source's threads and the UI thread
//! share, the fitting of a decoded picture to the block that shows it,
//! and the `video` block's LVGL object.
//!
//! Per source, one [`Slot`]: the source's reader puts each whole frame
//! it splits off the command's output there ([`Slot::put`], the newest
//! replaces one not yet decoded), its decoder takes them
//! ([`Slot::next_input`]), decodes and fits them to the block, and
//! publishes the result ([`Slot::publish`]). The UI thread shows a
//! published frame ([`pump`]) and, once LVGL has drawn it, lets the
//! decoder publish the next. So a frame nobody will see is never
//! decoded: the decoder follows the screen's frame rate, and a block
//! that is not drawn (hidden, scrolled away) stops it.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
#[cfg(test)]
use std::time::Duration;

use lvgl_sys as sys;

pub use crate::jpeg::{Frame, PixelFormat};

/// How a picture fills its block (schema 8.3, as `image`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Scaled to fit inside, centered.
    Contain,
    /// Scaled to cover, the middle kept.
    Cover,
    /// Stretched to the block.
    Fill,
    /// Its own size, centered.
    None,
}

impl Fit {
    pub fn parse(s: &str) -> Option<Fit> {
        Some(match s.trim() {
            "contain" => Fit::Contain,
            "cover" => Fit::Cover,
            "fill" => Fit::Fill,
            "none" => Fit::None,
            _ => return None,
        })
    }
}

/// The box a source's frames are fitted to: the size of the block
/// that shows them, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Want {
    pub width: u32,
    pub height: u32,
    pub fit: Fit,
}

/// What the decoder makes of a frame: fitted to the one box the
/// source is shown in, or (shown in boxes of other sizes or fits)
/// only decoded large enough to cover `w` x `h`, each block's LVGL
/// image fitting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Exact(Want),
    Cover(u32, u32),
}

#[derive(Default)]
struct State {
    /// The newest whole frame not yet taken by the decoder.
    input: Vec<u8>,
    input_seq: u64,
    /// The newest fitted frame, for the UI thread.
    frame: Option<Arc<Frame>>,
    frame_seq: u64,
    /// The UI has drawn the frame it took (or nothing waits to be
    /// drawn): the decoder may publish the next.
    drawn: bool,
    /// Each block's box, by its object.
    wants: Vec<Wanted>,
    /// Pixel buffers the UI let go of, for the decoder to fill again.
    spare: Vec<Vec<u8>>,
    /// Bumped when the source stops being shown: its buffers go.
    rest: u64,
    /// When the last frame was published.
    published: Option<std::time::Instant>,
}

/// A block's box and when it was last drawn (or made).
#[derive(Debug, Clone, Copy)]
struct Wanted {
    key: usize,
    want: Want,
    seen: std::time::Instant,
}

/// With no block drawing them, frames are still decoded (for `ok` and
/// the size a page may show), one a second. A block not drawn (nor
/// made) for as long has no say in the size frames are made at.
const UNSHOWN_GAP: std::time::Duration = std::time::Duration::from_secs(1);

/// What [`Slot::next_input`] woke for.
#[derive(Debug, PartialEq, Eq)]
pub enum Wake {
    /// A frame (its number), and what to make of it.
    Frame(u64, Option<Target>),
    /// The source is no longer shown: free what is held.
    Rest,
    /// Shutting down.
    Stop,
}

/// What one video source's reader, its decoder and the UI share.
pub struct Slot {
    state: Mutex<State>,
    changed: Condvar,
}

impl Slot {
    fn new() -> Slot {
        Slot { state: Mutex::new(State { drawn: true, ..State::default() }), changed: Condvar::new() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A whole frame from the source (reader side), filled by the
    /// caller outside the lock: swapped in, and `frame` gets back a
    /// buffer to fill next. It replaces one the decoder has not taken
    /// yet: true then (a dropped frame).
    pub fn put(&self, frame: &mut Vec<u8>) -> bool {
        let mut s = self.lock();
        let dropped = !s.input.is_empty();
        std::mem::swap(&mut s.input, frame);
        s.input_seq += 1;
        drop(s);
        frame.clear();
        self.changed.notify_all();
        dropped
    }

    /// The source is no longer shown (or restarts): forget its untaken
    /// frame and free the buffers held for it; the decoder frees its own.
    pub fn rest(&self) {
        let mut s = self.lock();
        s.input = Vec::new();
        s.spare = Vec::new();
        s.frame = None;
        // Nothing waits to be drawn: the next frame goes through.
        s.drawn = true;
        s.rest += 1;
        drop(s);
        self.changed.notify_all();
    }

    /// Wait (decoder side) for a frame newer than `seen` while the UI
    /// is ready for the next; the frame is swapped into `buf`. Also
    /// wakes for a [`Slot::rest`] after `rested` (which it updates) and,
    /// after [`wake_all`], when `stop` is set. No timeout: an idle
    /// source's decoder sleeps.
    pub fn next_input(&self, seen: u64, rested: &mut u64, buf: &mut Vec<u8>, stop: &std::sync::atomic::AtomicBool) -> Wake {
        let mut s = self.lock();
        loop {
            if stop.load(std::sync::atomic::Ordering::SeqCst) {
                return Wake::Stop;
            }
            if s.rest != *rested {
                *rested = s.rest;
                return Wake::Rest;
            }
            // Not drawn for a while (no block, or none drawn: hidden on
            // a kept page, `visible = false`, scrolled away): one a
            // second still, so `ok` and the size keep up.
            let ready = s.drawn || s.published.is_none_or(|t| t.elapsed() >= UNSHOWN_GAP);
            if s.input_seq > seen && !s.input.is_empty() && ready {
                buf.clear();
                std::mem::swap(buf, &mut s.input);
                return Wake::Frame(s.input_seq, target(&s.wants));
            }
            // Until the gap opens the gate (if it has not yet), else
            // until something changes: never a busy loop.
            let left = match (s.drawn, s.published) {
                (false, Some(t)) => UNSHOWN_GAP.saturating_sub(t.elapsed()),
                _ => std::time::Duration::ZERO,
            };
            s = if left.is_zero() {
                self.changed.wait(s).unwrap_or_else(|e| e.into_inner())
            } else {
                self.changed.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0
            };
        }
    }

    /// The last [`Slot::rest`] count (a new decoder starts from it).
    pub fn rested(&self) -> u64 {
        self.lock().rest
    }

    /// A buffer to decode or fit into: one the UI let go of, or new.
    pub fn spare_buffer(&self) -> Vec<u8> {
        self.lock().spare.pop().unwrap_or_default()
    }

    /// Give a buffer back for reuse (at most two are kept).
    pub fn recycle(&self, buf: Vec<u8>) {
        let mut s = self.lock();
        if s.spare.len() < 2 && buf.capacity() > 0 {
            s.spare.push(buf);
        }
    }

    /// A fitted frame for the UI (decoder side), from input taken while
    /// the rest count was `rested`; wakes the UI thread. Dropped if the
    /// source was rested since (hidden while it decoded).
    pub fn publish(&self, frame: Frame, rested: u64) {
        let mut s = self.lock();
        if s.rest != rested {
            return;
        }
        s.frame = Some(Arc::new(frame));
        s.frame_seq += 1;
        s.drawn = false;
        s.published = Some(std::time::Instant::now());
        drop(s);
        crate::ui::wake();
    }

    /// What frames are made for now.
    pub fn target(&self) -> Option<Target> {
        target(&self.lock().wants)
    }

    fn set_want(&self, key: usize, want: Want) {
        let mut s = self.lock();
        match s.wants.iter_mut().find(|w| w.key == key) {
            Some(w) => w.want = want,
            None => s.wants.push(Wanted { key, want, seen: std::time::Instant::now() }),
        }
    }

    /// Block `key` drew, showing frame `seq`.
    fn mark_drawn(&self, key: usize, seq: u64) {
        let mut s = self.lock();
        if let Some(w) = s.wants.iter_mut().find(|w| w.key == key) {
            w.seen = std::time::Instant::now();
        }
        if seq == s.frame_seq && !s.drawn {
            s.drawn = true;
            drop(s);
            self.changed.notify_all();
        }
    }

    /// Block `key` no longer shows this source's frames: let the decoder
    /// go on (a new block gets the newest).
    fn release(&self, key: usize) {
        let mut s = self.lock();
        s.wants.retain(|w| w.key != key);
        // The last block gone: nothing will draw what waits.
        if s.wants.is_empty() {
            s.drawn = true;
        }
        drop(s);
        self.changed.notify_all();
    }

    fn take_frame(&self, seen: u64) -> Option<(u64, Arc<Frame>)> {
        let s = self.lock();
        match &s.frame {
            Some(f) if s.frame_seq > seen => Some((s.frame_seq, f.clone())),
            _ => None,
        }
    }
}

fn slots() -> &'static Mutex<HashMap<String, Arc<Slot>>> {
    static SLOTS: OnceLock<Mutex<HashMap<String, Arc<Slot>>>> = OnceLock::new();
    SLOTS.get_or_init(Default::default)
}

/// Wake every decoder (shutdown and reload: they look at their stop
/// flag).
pub fn wake_all() {
    let all: Vec<Arc<Slot>> = slots().lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
    for s in all {
        // Under the lock, so a decoder about to wait cannot miss it.
        let _g = s.lock();
        s.changed.notify_all();
    }
}

/// The most pixels a decoded picture may have (a picture larger at
/// full size decodes at a smaller scale): the image limit of schema
/// 8.1.1, set from the screen once a `video` block is made.
static MAX_PIXELS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(2 * 800 * 480);

pub fn max_pixels() -> u64 {
    MAX_PIXELS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The boxes of the blocks drawn (or made) in the last second, else
/// of all: a block on a page kept off screen does not make the one on
/// screen get frames LVGL has to scale. One box: frames fitted to it.
/// Several that differ: decoded to cover the largest width and height,
/// fitted by each block.
fn target(wants: &[Wanted]) -> Option<Target> {
    let live: Vec<Want> = wants.iter().filter(|w| w.seen.elapsed() < UNSHOWN_GAP).map(|w| w.want).collect();
    let all: Vec<Want>;
    let boxes = if live.is_empty() {
        all = wants.iter().map(|w| w.want).collect();
        &all
    } else {
        &live
    };
    let first = boxes.first()?;
    if boxes.iter().all(|w| w == first) {
        return Some(Target::Exact(*first));
    }
    let w = boxes.iter().map(|w| w.width).max().unwrap_or(0);
    let h = boxes.iter().map(|w| w.height).max().unwrap_or(0);
    Some(Target::Cover(w, h))
}

/// The slot of source `name` (made on first use, kept for the life of
/// the process: a reload's new reader and decoder find the same one).
pub fn slot(name: &str) -> Arc<Slot> {
    let mut m = slots().lock().unwrap_or_else(|e| e.into_inner());
    m.entry(name.to_string()).or_insert_with(|| Arc::new(Slot::new())).clone()
}

// ---------------------------------------------------------------------------
// Fitting (decoder side)
// ---------------------------------------------------------------------------

/// The size a `w` x `h` picture is shown at in `want`.
pub fn fitted_size(w: u32, h: u32, want: Want) -> (u32, u32) {
    let (bw, bh) = (want.width.max(1), want.height.max(1));
    match want.fit {
        Fit::Cover | Fit::Fill => (bw, bh),
        Fit::None => (w, h),
        Fit::Contain => {
            // The side that limits keeps the box's size exactly.
            if u64::from(w) * u64::from(bh) >= u64::from(h) * u64::from(bw) {
                (bw, ((u64::from(h) * u64::from(bw) + u64::from(w) / 2) / u64::from(w.max(1))).max(1) as u32)
            } else {
                (((u64::from(w) * u64::from(bh) + u64::from(h) / 2) / u64::from(h.max(1))).max(1) as u32, bh)
            }
        }
    }
}

/// The DCT scale (eighths) a `w` x `h` JPEG is decoded at for
/// `target`: the smallest that still needs no upscaling.
pub fn decode_eighths(w: u32, h: u32, target: Option<Target>) -> u32 {
    let want = match target {
        None => return 8,
        Some(Target::Cover(bw, bh)) => return crate::jpeg::eighths_to_cover((w, h), (bw, bh)),
        Some(Target::Exact(want)) => want,
    };
    let target = match want.fit {
        Fit::None => return 8,
        Fit::Cover | Fit::Fill => (want.width, want.height),
        Fit::Contain => fitted_size(w, h, want),
    };
    crate::jpeg::eighths_to_cover((w, h), target)
}

/// Fit `src` (XRGB8888) to `want` into `out`'s buffer: scaled down by
/// area averaging, up by the nearest pixel; `cover` keeps the middle.
/// None when it already has that size (show `src` as it is).
pub fn fit_frame(src: &Frame, target: Option<Target>, out: &mut Frame) -> Option<()> {
    let Some(Target::Exact(want)) = target else { return None };
    // A frame whose pixels do not match its size is not touched.
    if src.data.len() < src.width as usize * src.height as usize * 4 {
        return None;
    }
    let (ow, oh) = fitted_size(src.width, src.height, want);
    if (ow, oh) == (src.width, src.height) || ow == 0 || oh == 0 || src.width == 0 || src.height == 0 {
        return None;
    }
    // The part of the source that is shown: all of it, or for `cover`
    // the middle with the box's shape.
    let (sw, sh) = (src.width as u64, src.height as u64);
    let (cx, cy, cw, ch) = if want.fit == Fit::Cover {
        if sw * u64::from(oh) > sh * u64::from(ow) {
            let cw = (sh * u64::from(ow) / u64::from(oh)).max(1);
            ((sw - cw) / 2, 0, cw, sh)
        } else {
            let ch = (sw * u64::from(oh) / u64::from(ow)).max(1);
            (0, (sh - ch) / 2, sw, ch)
        }
    } else {
        (0, 0, sw, sh)
    };
    resample(src, (cx as usize, cy as usize, cw as usize, ch as usize), ow as usize, oh as usize, out);
    Some(())
}

/// Taps of a box filter from `len` source pixels (from `start`) onto
/// `out`: each output pixel's first source pixel and `taps` weights
/// (summing to `one`), the share of its area each covers.
struct Taps {
    first: Vec<usize>,
    taps: usize,
    weights: Vec<u32>,
}

/// The most taps a fitted axis may need for the fixed-tap filter; a
/// larger shrink (only below the decoder's 1/8) takes the plain sum.
const MAX_TAPS: usize = 8;

fn taps(start: usize, len: usize, out: usize, one: u32) -> Option<Taps> {
    // Source pixel j covers [j*out, (j+1)*out), output i covers
    // [i*len, (i+1)*len): integers, so the overlaps are exact.
    let (l, o) = (len as u64, out as u64);
    let n = (0..out)
        .map(|i| {
            let (a, b) = (i as u64 * l, (i as u64 + 1) * l);
            (b.div_ceil(o) - a / o) as usize
        })
        .max()?;
    if n > MAX_TAPS {
        return None;
    }
    let mut first = Vec::with_capacity(out);
    let mut weights = vec![0u32; out * n];
    for (i, w) in weights.chunks_exact_mut(n).enumerate() {
        let (a, b) = (i as u64 * l, (i as u64 + 1) * l);
        let j0 = (a / o).min(l - n as u64);
        first.push(start + j0 as usize);
        let mut total = 0;
        let mut big = 0;
        for (k, w) in w.iter_mut().enumerate() {
            let (pa, pb) = ((j0 + k as u64) * o, (j0 + k as u64 + 1) * o);
            let overlap = pb.min(b).saturating_sub(pa.max(a));
            *w = ((overlap * u64::from(one) + l / 2) / l) as u32;
            total += *w;
            if *w > 0 {
                big = k;
            }
        }
        // Rounding: the sum is `one` exactly.
        w[big] = (w[big] + one).saturating_sub(total);
    }
    Some(Taps { first, taps: n, weights })
}

/// Area average of the source rectangle `(x, y, w, h)` onto `ow` x `oh`
/// (each output pixel the mean of the source area it covers; the
/// nearest pixel where it grows both ways). A fixed-tap, separable
/// filter, down then across: no division or data-dependent loop per
/// pixel (the Pi's A53 spent more fitting a 640x480 frame than
/// decoding it).
fn resample(src: &Frame, (x0, y0, cw, ch): (usize, usize, usize, usize), ow: usize, oh: usize, out: &mut Frame) {
    let sstride = src.width as usize * 4;
    out.data.clear();
    out.data.resize(ow * oh * 4, 0);
    let span = |i: usize, start: usize, len: usize, n: usize| {
        let a = start + i * len / n;
        (a, (start + (i + 1) * len / n).max(a + 1))
    };
    if cw <= ow && ch <= oh {
        // Growing (or the same) both ways: one source pixel each.
        let cols: Vec<usize> = (0..ow).map(|i| span(i, x0, cw, ow).0).collect();
        for (oy, row) in out.data.chunks_exact_mut(ow * 4).enumerate() {
            let line = &src.data[span(oy, y0, ch, oh).0 * sstride..][..sstride];
            for (o, &xa) in row.chunks_exact_mut(4).zip(&cols) {
                o.copy_from_slice(&line[xa * 4..xa * 4 + 4]);
                o[3] = 0xFF;
            }
        }
    } else if let (Some(tx), Some(ty)) = (taps(0, cw, ow, 4096), taps(y0, ch, oh, 256)) {
        // Down first: the source rows an output row covers, blended
        // with Q8 weights (bytes times at most 256: u16, contiguous, so
        // vectorized); then across that one row, Q12 weights.
        let mut down = vec![0u16; cw * 4];
        for (oy, row) in out.data.chunks_exact_mut(ow * 4).enumerate() {
            let fy = ty.first[oy];
            down.fill(0);
            for (k, &w) in ty.weights[oy * ty.taps..][..ty.taps].iter().enumerate() {
                if w == 0 {
                    continue;
                }
                let line = &src.data[(fy + k) * sstride + x0 * 4..][..cw * 4];
                let w = w as u16;
                for (a, &p) in down.iter_mut().zip(line) {
                    *a += u16::from(p) * w;
                }
            }
            across(&down, &tx, row);
        }
    } else {
        // A shrink past MAX_TAPS: the plain mean of each output pixel's
        // whole source pixels.
        let spans_x: Vec<(usize, usize)> = (0..ow).map(|i| span(i, x0, cw, ow)).collect();
        let mut acc = vec![0u64; ow * 3];
        for (oy, row) in out.data.chunks_exact_mut(ow * 4).enumerate() {
            let (a, b) = span(oy, y0, ch, oh);
            acc.fill(0);
            for sy in a..b {
                let line = &src.data[sy * sstride..][..sstride];
                for (sum, &(xa, xb)) in acc.chunks_exact_mut(3).zip(&spans_x) {
                    for p in line[xa * 4..xb * 4].chunks_exact(4) {
                        sum[0] += u64::from(p[0]);
                        sum[1] += u64::from(p[1]);
                        sum[2] += u64::from(p[2]);
                    }
                }
            }
            for ((o, sum), &(xa, xb)) in row.chunks_exact_mut(4).zip(acc.chunks_exact(3)).zip(&spans_x) {
                let n = ((b - a) * (xb - xa)) as u64;
                o[0] = ((sum[0] + n / 2) / n) as u8;
                o[1] = ((sum[1] + n / 2) / n) as u8;
                o[2] = ((sum[2] + n / 2) / n) as u8;
                o[3] = 0xFF;
            }
        }
    }
    out.width = ow as u32;
    out.height = oh as u32;
    out.format = PixelFormat::Xrgb8888;
}

/// One blended row (Q8, 4 values a pixel) filtered across into `row`
/// (XRGB8888), with the tap count a constant so its loop unrolls.
fn across(down: &[u16], tx: &Taps, row: &mut [u8]) {
    match tx.taps {
        1 => across_n::<1>(down, tx, row),
        2 => across_n::<2>(down, tx, row),
        3 => across_n::<3>(down, tx, row),
        4 => across_n::<4>(down, tx, row),
        5 => across_n::<5>(down, tx, row),
        6 => across_n::<6>(down, tx, row),
        7 => across_n::<7>(down, tx, row),
        _ => across_n::<MAX_TAPS>(down, tx, row),
    }
}

fn across_n<const N: usize>(down: &[u16], tx: &Taps, row: &mut [u8]) {
    for ((o, &fx), w) in row.chunks_exact_mut(4).zip(&tx.first).zip(tx.weights.chunks_exact(N)) {
        let px = &down[fx * 4..][..N * 4];
        let (mut b, mut g, mut r) = (0u32, 0u32, 0u32);
        for k in 0..N {
            b += u32::from(px[k * 4]) * w[k];
            g += u32::from(px[k * 4 + 1]) * w[k];
            r += u32::from(px[k * 4 + 2]) * w[k];
        }
        // Q8 times Q12: Q20.
        o[0] = ((b + (1 << 19)) >> 20) as u8;
        o[1] = ((g + (1 << 19)) >> 20) as u8;
        o[2] = ((r + (1 << 19)) >> 20) as u8;
        o[3] = 0xFF;
    }
}

/// The pixel layouts a `raw` source can send (ffmpeg's `-pix_fmt`
/// names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawFormat {
    Rgb565le,
    Rgb24,
    Bgr24,
    Rgba,
    Bgra,
    Rgb0,
    Bgr0,
    Gray,
}

impl RawFormat {
    pub const NAMES: &'static [&'static str] = &["rgb565le", "rgb24", "bgr24", "rgba", "bgra", "rgb0", "bgr0", "gray"];

    pub fn parse(s: &str) -> Option<RawFormat> {
        Some(match s.trim() {
            "rgb565le" => RawFormat::Rgb565le,
            "rgb24" => RawFormat::Rgb24,
            "bgr24" => RawFormat::Bgr24,
            "rgba" => RawFormat::Rgba,
            "bgra" => RawFormat::Bgra,
            "rgb0" => RawFormat::Rgb0,
            "bgr0" => RawFormat::Bgr0,
            "gray" => RawFormat::Gray,
            _ => return None,
        })
    }

    pub fn bytes(self) -> usize {
        match self {
            RawFormat::Gray => 1,
            RawFormat::Rgb565le => 2,
            RawFormat::Rgb24 | RawFormat::Bgr24 => 3,
            RawFormat::Rgba | RawFormat::Bgra | RawFormat::Rgb0 | RawFormat::Bgr0 => 4,
        }
    }
}

/// A raw `w` x `h` frame in `format` as XRGB8888 into `out`. False when
/// `bytes` is not one frame.
pub fn raw_to_xrgb(format: RawFormat, w: u32, h: u32, bytes: &[u8], out: &mut Frame) -> bool {
    let n = w as usize * h as usize;
    if bytes.len() != n * format.bytes() {
        return false;
    }
    out.data.clear();
    out.data.reserve(n * 4);
    let px = |o: &mut Vec<u8>, r: u8, g: u8, b: u8| o.extend_from_slice(&[b, g, r, 0xFF]);
    match format {
        RawFormat::Gray => bytes.iter().for_each(|&v| px(&mut out.data, v, v, v)),
        RawFormat::Rgb565le => bytes.chunks_exact(2).for_each(|p| {
            let v = u16::from_le_bytes([p[0], p[1]]);
            let (r, g, b) = ((v >> 11) & 0x1F, (v >> 5) & 0x3F, v & 0x1F);
            px(&mut out.data, ((r << 3) | (r >> 2)) as u8, ((g << 2) | (g >> 4)) as u8, ((b << 3) | (b >> 2)) as u8);
        }),
        RawFormat::Rgb24 => bytes.chunks_exact(3).for_each(|p| px(&mut out.data, p[0], p[1], p[2])),
        RawFormat::Bgr24 => bytes.chunks_exact(3).for_each(|p| px(&mut out.data, p[2], p[1], p[0])),
        RawFormat::Rgba | RawFormat::Rgb0 => bytes.chunks_exact(4).for_each(|p| px(&mut out.data, p[0], p[1], p[2])),
        RawFormat::Bgra | RawFormat::Bgr0 => bytes.chunks_exact(4).for_each(|p| px(&mut out.data, p[2], p[1], p[0])),
    }
    out.width = w;
    out.height = h;
    out.format = PixelFormat::Xrgb8888;
    true
}

// ---------------------------------------------------------------------------
// The `video` block (UI thread)
// ---------------------------------------------------------------------------

struct Shown {
    obj: *mut sys::lv_obj_t,
    /// The slot's rest count its frame is from: a rest since clears it.
    rested: u64,
    source: String,
    fit: Fit,
    slot: Arc<Slot>,
    /// What LVGL reads: points into `frame`.
    dsc: Box<sys::lv_image_dsc_t>,
    frame: Option<Arc<Frame>>,
    seq: u64,
}

// No LVGL call is made while `SHOWN` is borrowed: `lv_image_set_src`
// lays out the whole screen at once (for contain, cover, fill), which
// sends SIZE_CHANGED to any block (one just built, on another page)
// and its handler reads `SHOWN` (a panic, on the Pi, switching pages).
thread_local! {
    static SHOWN: std::cell::RefCell<Vec<Shown>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Point image `obj` at `src` (a frame's `dsc` in `SHOWN`, or null for
/// no picture), with `SHOWN` not borrowed.
fn set_src(obj: *mut sys::lv_obj_t, src: *const sys::lv_image_dsc_t) {
    debug_assert!(SHOWN.with(|s| s.try_borrow_mut().is_ok()), "set_src with SHOWN borrowed");
    // SAFETY: a live image object (its entry leaves `SHOWN` on DELETE);
    // `src` is null or an entry's boxed `dsc`, which with the pixels it
    // points to lives until the object is deleted or its next frame.
    unsafe { sys::lv_image_set_src(obj, src.cast()) };
}

/// Show source `source`'s frames in `obj` (an `lv_image`), fitted
/// `fit`; again with other values to change them.
pub(crate) fn attach(obj: *mut sys::lv_obj_t, source: &str, fit: Fit) {
    MAX_PIXELS.store(crate::ui::image_pixel_cap(), std::sync::atomic::Ordering::Relaxed);
    // (known, the frame it showed from another source)
    let (known, old) = SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let Some(e) = s.iter_mut().find(|e| e.obj == obj) else { return (false, None) };
        let mut old = None;
        if e.source != source {
            e.slot.release(obj as usize);
            old = e.frame.take().map(|f| (e.slot.clone(), f));
            e.source = source.to_string();
            e.slot = slot(source);
            e.rested = e.slot.rested();
            e.seq = 0;
        }
        e.fit = fit;
        (true, old)
    });
    if let Some((sl, f)) = old {
        set_src(obj, std::ptr::null());
        recycle(&sl, Some(f));
    }
    if !known {
        let dsc: Box<sys::lv_image_dsc_t> = Box::default();
        let sl = slot(source);
        let mut e = Shown { obj, rested: sl.rested(), source: source.to_string(), fit, slot: sl, dsc, frame: None, seq: 0 };
        // The newest frame at once: a page built again does not wait
        // for the next one blank.
        let src = e.slot.take_frame(0).map(|(seq, frame)| {
            show(&mut e, seq, frame);
            &*e.dsc as *const sys::lv_image_dsc_t
        });
        SHOWN.with(|s| s.borrow_mut().push(e));
        if let Some(src) = src {
            set_src(obj, src);
        }
    }
    // The decoder fits frames to the block itself, so LVGL only scales
    // a frame fitted for another block of the same source.
    let align = match fit {
        Fit::Contain => sys::lv_image_align_t_LV_IMAGE_ALIGN_CONTAIN,
        Fit::Cover => sys::lv_image_align_t_LV_IMAGE_ALIGN_COVER,
        Fit::Fill => sys::lv_image_align_t_LV_IMAGE_ALIGN_STRETCH,
        Fit::None => sys::lv_image_align_t_LV_IMAGE_ALIGN_CENTER,
    };
    unsafe { sys::lv_image_set_inner_align(obj, align) };
    tell_size(obj);
}

/// Make `obj` (a new `lv_image`) a `video` block: its events, whether
/// or not it ever shows a source (so a block with and without one are
/// the same object to `--verify`).
pub(crate) fn init(obj: *mut sys::lv_obj_t) {
    // SAFETY: a live object, made on this (the UI) thread.
    unsafe {
        sys::lv_obj_add_event_cb(obj, Some(on_event), sys::lv_event_code_t_LV_EVENT_DELETE, std::ptr::null_mut());
        sys::lv_obj_add_event_cb(obj, Some(on_event), sys::lv_event_code_t_LV_EVENT_SIZE_CHANGED, std::ptr::null_mut());
        sys::lv_obj_add_event_cb(obj, Some(on_event), sys::lv_event_code_t_LV_EVENT_DRAW_MAIN_END, std::ptr::null_mut());
    }
}

/// `obj` shows no source any more (its `source` turned empty).
pub(crate) fn detach(obj: *mut sys::lv_obj_t) {
    let gone = SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let i = s.iter().position(|x| x.obj == obj)?;
        Some(s.swap_remove(i))
    });
    if let Some(g) = gone {
        g.slot.release(obj as usize);
        // Pointed away from the frame before it goes.
        set_src(obj, std::ptr::null());
        recycle(&g.slot, g.frame);
    }
}

/// Tell the decoder the size `obj` is laid out at.
fn tell_size(obj: *mut sys::lv_obj_t) {
    let (w, h) = unsafe { (sys::lv_obj_get_width(obj), sys::lv_obj_get_height(obj)) };
    if w < 1 || h < 1 {
        return;
    }
    SHOWN.with(|s| {
        if let Some(e) = s.borrow().iter().find(|e| e.obj == obj) {
            e.slot.set_want(obj as usize, Want { width: w as u32, height: h as u32, fit: e.fit });
        }
    });
}

unsafe extern "C" fn on_event(e: *mut sys::lv_event_t) {
    // SAFETY: registered on a live object in `init`.
    let (obj, code) = unsafe { (sys::lv_event_get_target(e) as *mut sys::lv_obj_t, sys::lv_event_get_code(e)) };
    match code {
        sys::lv_event_code_t_LV_EVENT_DELETE => {
            let gone = SHOWN.with(|s| {
                let mut s = s.borrow_mut();
                let i = s.iter().position(|x| x.obj == obj)?;
                Some(s.swap_remove(i))
            });
            if let Some(g) = gone {
                g.slot.release(obj as usize);
                recycle(&g.slot, g.frame);
            }
        }
        sys::lv_event_code_t_LV_EVENT_SIZE_CHANGED => tell_size(obj),
        sys::lv_event_code_t_LV_EVENT_DRAW_MAIN_END => SHOWN.with(|s| {
            if let Some(x) = s.borrow().iter().find(|x| x.obj == obj) {
                x.slot.mark_drawn(obj as usize, x.seq);
            }
        }),
        _ => {}
    }
}

/// A frame no block shows any more goes back to its decoder.
fn recycle(slot: &Slot, frame: Option<Arc<Frame>>) {
    if let Some(f) = frame.and_then(|f| Arc::try_unwrap(f).ok()) {
        slot.recycle(f.data);
    }
}

/// Show each `video` block's newest frame (UI thread, each pass of the
/// main loop). True when one changed (LVGL redraws it on its next
/// frame).
pub fn pump() -> bool {
    let mut old = Vec::new();
    // (object, what it shows now), applied once `SHOWN` is released.
    let mut sets: Vec<(*mut sys::lv_obj_t, *const sys::lv_image_dsc_t)> = Vec::new();
    SHOWN.with(|s| {
        for e in s.borrow_mut().iter_mut() {
            // The source stopped (hidden, restarted): its last picture
            // is not shown as if it were live.
            let rested = e.slot.rested();
            if rested != e.rested {
                e.rested = rested;
                if let Some(prev) = e.frame.take() {
                    sets.push((e.obj, std::ptr::null()));
                    old.push((e.slot.clone(), prev));
                }
            }
            let Some((seq, frame)) = e.slot.take_frame(e.seq) else { continue };
            if let Some(prev) = show(e, seq, frame) {
                old.push((e.slot.clone(), prev));
            }
            sets.push((e.obj, &*e.dsc));
        }
    });
    let changed = !sets.is_empty();
    for (obj, src) in sets {
        set_src(obj, src);
    }
    for (slot, f) in old {
        recycle(&slot, Some(f));
    }
    changed
}

/// Fill `e`'s `dsc` for `frame` (the caller then points the image at
/// it with `set_src`); returns the frame it showed before.
fn show(e: &mut Shown, seq: u64, frame: Arc<Frame>) -> Option<Arc<Frame>> {
    e.seq = seq;
    let d = &mut *e.dsc;
    d.header.set_magic(sys::LV_IMAGE_HEADER_MAGIC as _);
    d.header.set_cf(sys::lv_color_format_t_LV_COLOR_FORMAT_XRGB8888 as _);
    d.header.set_w(frame.width as _);
    d.header.set_h(frame.height as _);
    d.header.set_stride((frame.width * 4) as _);
    d.data_size = frame.data.len() as _;
    d.data = frame.data.as_ptr();
    e.frame.replace(frame)
}

/// The source `obj` shows, if it is a `video` block.
pub(crate) fn source_of(obj: *mut sys::lv_obj_t) -> Option<String> {
    SHOWN.with(|s| s.borrow().iter().find(|e| e.obj == obj).map(|e| e.source.clone()))
}

/// How many `video` blocks are on live objects (tests, `ctl status`).
pub fn shown_count() -> usize {
    SHOWN.with(|s| s.borrow().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Frame {
        let mut data = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = f(x, y);
                data.extend_from_slice(&[b, g, r, 0xFF]);
            }
        }
        Frame { width: w, height: h, format: PixelFormat::Xrgb8888, data }
    }

    fn want(w: u32, h: u32, fit: Fit) -> Option<Target> {
        Some(Target::Exact(Want { width: w, height: h, fit }))
    }

    #[test]
    fn fitted_sizes() {
        assert_eq!(fitted_size(640, 480, Want { width: 400, height: 240, fit: Fit::Contain }), (320, 240));
        assert_eq!(fitted_size(1280, 720, Want { width: 400, height: 400, fit: Fit::Contain }), (400, 225));
        assert_eq!(fitted_size(640, 480, Want { width: 400, height: 240, fit: Fit::Cover }), (400, 240));
        assert_eq!(fitted_size(640, 480, Want { width: 400, height: 240, fit: Fit::None }), (640, 480));
    }

    #[test]
    fn decode_scale_never_needs_upscaling() {
        // 1280x720 into 400x240 cover: 1/2 (640x360) covers, 1/4 does not.
        assert_eq!(decode_eighths(1280, 720, want(400, 240, Fit::Cover)), 4);
        // Contain into 400x400: shown at 400x225; 1/4 (320x180) is short.
        assert_eq!(decode_eighths(1280, 720, want(400, 400, Fit::Contain)), 4);
        assert_eq!(decode_eighths(1280, 720, want(160, 90, Fit::Contain)), 1);
        assert_eq!(decode_eighths(640, 480, None), 8);
        assert_eq!(decode_eighths(640, 480, want(10, 10, Fit::None)), 8);
        // Shown in two boxes: covers the larger, fitted by LVGL.
        assert_eq!(decode_eighths(1280, 720, Some(Target::Cover(400, 300))), 4);
    }

    #[test]
    fn one_box_is_fitted_several_are_covered() {
        let a = Want { width: 400, height: 300, fit: Fit::Contain };
        let b = Want { width: 200, height: 360, fit: Fit::Cover };
        let now = std::time::Instant::now();
        let old = now - 2 * UNSHOWN_GAP;
        let w = |key, want, seen| Wanted { key, want, seen };
        assert_eq!(target(&[]), None);
        assert_eq!(target(&[w(1, a, now), w(2, a, now)]), Some(Target::Exact(a)));
        assert_eq!(target(&[w(1, a, now), w(2, b, now)]), Some(Target::Cover(400, 360)));
        // A block not drawn for a while (on a page kept off screen) has
        // no say while another is drawn; with none drawn, all do.
        assert_eq!(target(&[w(1, a, old), w(2, b, now)]), Some(Target::Exact(b)));
        assert_eq!(target(&[w(1, a, old), w(2, b, old)]), Some(Target::Cover(400, 360)));
        let src = Frame { width: 8, height: 8, format: PixelFormat::Xrgb8888, data: vec![0; 256] };
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
        assert!(fit_frame(&src, Some(Target::Cover(4, 4)), &mut out).is_none());
    }

    #[test]
    fn resample_is_the_mean_of_the_area_covered() {
        // Against a plain per-pixel reference: the exact mean of the
        // source area each output pixel covers (shrinking, or shrinking
        // one way and growing the other, a cropped middle); the nearest
        // pixel growing both ways; whole pixels past MAX_TAPS. At most 1
        // off (the rounding).
        let (w, h) = (37usize, 23usize);
        let mut seed = 7u32;
        let data: Vec<u8> = (0..w * h * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (seed >> 16) as u8
            })
            .collect();
        let src = Frame { width: w as u32, height: h as u32, format: PixelFormat::Xrgb8888, data };
        let at = |x: usize, y: usize, c: usize| f64::from(src.data[(y * w + x) * 4 + c]);
        // The share of source pixel `j` (of `len` from `start`) in output `i` of `n`.
        let share = |i: usize, j: usize, start: usize, len: usize, n: usize| {
            let (a, b) = (i as f64 * len as f64 / n as f64, (i + 1) as f64 * len as f64 / n as f64);
            let (pa, pb) = ((j - start) as f64, (j - start + 1) as f64);
            (pb.min(b) - pa.max(a)).max(0.0) / (b - a)
        };
        for (rect, ow, oh) in [((0, 0, 37, 23), 10, 7), ((0, 0, 37, 23), 25, 20), ((3, 2, 30, 18), 11, 40), ((5, 4, 20, 12), 20, 12), ((0, 0, 37, 23), 80, 50), ((0, 0, 37, 23), 2, 1)] {
            let (x0, y0, cw, ch) = rect;
            let mut out = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
            resample(&src, rect, ow, oh, &mut out);
            assert_eq!((out.width as usize, out.height as usize, out.data.len()), (ow, oh, ow * oh * 4));
            let grows = cw <= ow && ch <= oh;
            let whole = taps(0, cw, ow, 4096).is_none() || taps(y0, ch, oh, 256).is_none();
            for oy in 0..oh {
                for ox in 0..ow {
                    for c in 0..3 {
                        let want = if grows {
                            at(x0 + ox * cw / ow, y0 + oy * ch / oh, c)
                        } else if whole {
                            let (ya, yb) = (y0 + oy * ch / oh, (y0 + (oy + 1) * ch / oh).max(y0 + oy * ch / oh + 1));
                            let (xa, xb) = (x0 + ox * cw / ow, (x0 + (ox + 1) * cw / ow).max(x0 + ox * cw / ow + 1));
                            let sum: f64 = (ya..yb).flat_map(|y| (xa..xb).map(move |x| (x, y))).map(|(x, y)| at(x, y, c)).sum();
                            sum / ((yb - ya) * (xb - xa)) as f64
                        } else {
                            (y0..y0 + ch)
                                .flat_map(|y| (x0..x0 + cw).map(move |x| (x, y)))
                                .map(|(x, y)| at(x, y, c) * share(ox, x, x0, cw, ow) * share(oy, y, y0, ch, oh))
                                .sum()
                        };
                        let got = f64::from(out.data[(oy * ow + ox) * 4 + c]);
                        assert!((want - got).abs() <= 1.0, "{rect:?} -> {ow}x{oh} at {ox},{oy} c{c}: {got} vs {want:.2}");
                    }
                    assert_eq!(out.data[(oy * ow + ox) * 4 + 3], 0xFF);
                }
            }
        }
    }

    #[test]
    fn cover_keeps_the_middle() {
        // Left third red, middle green, right blue; cover into a square
        // keeps the green middle.
        let src = solid(300, 100, |x, _| if x < 100 { [255, 0, 0] } else if x < 200 { [0, 255, 0] } else { [0, 0, 255] });
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
        fit_frame(&src, want(50, 50, Fit::Cover), &mut out).unwrap();
        assert_eq!((out.width, out.height), (50, 50));
        assert!(out.data.chunks(4).all(|p| p == [0, 255, 0, 255]));
    }

    #[test]
    fn contain_and_fill_average_down() {
        let src = solid(4, 2, |x, _| if x % 2 == 0 { [200, 0, 0] } else { [0, 0, 100] });
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
        fit_frame(&src, want(2, 1, Fit::Fill), &mut out).unwrap();
        assert_eq!((out.width, out.height), (2, 1));
        assert_eq!(&out.data[..4], &[50, 0, 100, 255]);
        // Same size: shown as it is.
        assert!(fit_frame(&src, want(4, 2, Fit::Fill), &mut out).is_none());
        // Up: the nearest pixel.
        fit_frame(&src, want(8, 4, Fit::Fill), &mut out).unwrap();
        assert_eq!((out.width, out.height), (8, 4));
        assert_eq!(&out.data[..8], &[0, 0, 200, 255, 0, 0, 200, 255]);
    }

    #[test]
    fn raw_formats_convert() {
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
        assert!(raw_to_xrgb(RawFormat::Rgb24, 1, 1, &[1, 2, 3], &mut out));
        assert_eq!(out.data, [3, 2, 1, 255]);
        assert!(raw_to_xrgb(RawFormat::Bgr0, 1, 1, &[1, 2, 3, 9], &mut out));
        assert_eq!(out.data, [1, 2, 3, 255]);
        // Pure red in RGB565.
        assert!(raw_to_xrgb(RawFormat::Rgb565le, 1, 1, &0xF800u16.to_le_bytes(), &mut out));
        assert_eq!(out.data, [0, 0, 255, 255]);
        assert!(raw_to_xrgb(RawFormat::Gray, 2, 1, &[7, 8], &mut out));
        assert_eq!(out.data, [7, 7, 7, 255, 8, 8, 8, 255]);
        // Not one frame.
        assert!(!raw_to_xrgb(RawFormat::Rgb24, 2, 2, &[0; 11], &mut out));
        for n in RawFormat::NAMES {
            assert!(RawFormat::parse(n).is_some(), "{n}");
        }
    }

    #[test]
    fn an_undrawn_frame_past_the_gap_does_not_spin_the_decoder() {
        // Published, never drawn, nothing new: the decoder sleeps (here
        // until stopped), it does not poll.
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        let s = Arc::new(Slot::new());
        let mut rested = s.rested();
        s.publish(Frame { width: 1, height: 1, format: PixelFormat::Xrgb8888, data: vec![0; 4] }, rested);
        s.lock().published = Some(std::time::Instant::now() - Duration::from_secs(5));
        let stop = Arc::new(AtomicBool::new(false));
        let loops = Arc::new(AtomicU32::new(0));
        let (s2, stop2, loops2) = (s.clone(), stop.clone(), loops.clone());
        let t = std::thread::spawn(move || {
            let mut buf = Vec::new();
            loop {
                loops2.fetch_add(1, Ordering::SeqCst);
                if s2.next_input(0, &mut rested, &mut buf, &stop2) == Wake::Stop {
                    return;
                }
            }
        });
        std::thread::sleep(Duration::from_millis(300));
        stop.store(true, Ordering::SeqCst);
        {
            let _g = s.lock();
            s.changed.notify_all();
        }
        t.join().unwrap();
        assert_eq!(loops.load(Ordering::SeqCst), 1, "woke without cause");
        // A frame that comes now passes the open gate.
        let mut f = b"x".to_vec();
        s.put(&mut f);
        let mut r = s.rested();
        let mut buf = Vec::new();
        assert!(matches!(s.next_input(0, &mut r, &mut buf, &AtomicBool::new(false)), Wake::Frame(..)));
    }

    #[test]
    fn a_frame_decoded_across_a_rest_is_dropped() {
        let s = Slot::new();
        let before = s.rested();
        s.rest();
        s.publish(Frame { width: 1, height: 1, format: PixelFormat::Xrgb8888, data: vec![0; 4] }, before);
        assert!(s.take_frame(0).is_none());
    }

    #[test]
    fn slot_hands_over_the_newest_and_waits_for_the_draw() {
        use std::sync::atomic::AtomicBool;
        let s = Slot::new();
        let stop = AtomicBool::new(false);
        let mut rested = s.rested();
        let mut f = b"one".to_vec();
        assert!(!s.put(&mut f));
        assert!(f.is_empty(), "a buffer comes back to fill");
        f.extend_from_slice(b"two");
        assert!(s.put(&mut f), "an untaken frame is replaced");
        let mut buf = Vec::new();
        let Wake::Frame(seq, _) = s.next_input(0, &mut rested, &mut buf, &stop) else { panic!() };
        assert_eq!(buf, b"two");
        f.extend_from_slice(b"three");
        s.put(&mut f);
        s.publish(Frame { width: 1, height: 1, format: PixelFormat::Xrgb8888, data: vec![0; 4] }, rested);
        // Published, not drawn: the decoder waits (here: until rest).
        let s = Arc::new(s);
        let s2 = s.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            s2.rest();
        });
        let mut rb = Vec::new();
        assert_eq!(s.next_input(seq, &mut rested, &mut rb, &stop), Wake::Rest);
        t.join().unwrap();
        // Rested: the untaken frame is gone.
        f.extend_from_slice(b"four");
        s.put(&mut f);
        assert!(matches!(s.next_input(seq, &mut rested, &mut buf, &stop), Wake::Frame(..)));
        assert_eq!(buf, b"four");
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(s.next_input(seq, &mut rested, &mut buf, &stop), Wake::Stop);
    }
}
