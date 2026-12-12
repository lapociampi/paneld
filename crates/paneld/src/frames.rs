//! Splitting a video source's output into whole frames (ADR 0026).
//!
//! `mjpeg`: JPEG pictures one after another, with anything between
//! them skipped (multipart headers and boundaries as `curl` prints an
//! MJPEG-over-HTTP stream, blank lines). A picture is found by its
//! structure, not by a delimiter: it starts at `FF D8 FF`, its marker
//! segments are skipped by their lengths (so an EXIF thumbnail inside
//! does not end it), and each scan is read up to the next marker that is
//! not a restart; the picture ends at `FF D9`.
//!
//! `raw`: frames of a fixed number of bytes, back to back.

/// The largest JPEG picture taken (a 4K camera picture at high quality
/// is about 2 MiB).
pub const MAX_JPEG: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// Looking for `FF D8 FF`.
    Seek,
    /// At a marker of the picture that starts at `start` (`pos` is an
    /// `FF` before its code).
    Marker,
    /// In a scan's entropy-coded data.
    Scan,
}

/// Cuts JPEG pictures out of a byte stream. Linear in what it is
/// given: each byte is looked at a bounded number of times, and the
/// buffer is compacted once per [`Mjpeg::push`].
pub struct Mjpeg {
    buf: Vec<u8>,
    /// Where the picture being read starts (or where seeking goes on).
    start: usize,
    /// Where the next look starts.
    pos: usize,
    at: At,
    /// The picture has had a scan (an end before one is not a picture).
    scanned: bool,
    max: usize,
    /// Pictures dropped as too large or broken.
    pub dropped: u64,
}

impl Mjpeg {
    pub fn new(max: usize) -> Mjpeg {
        Mjpeg { buf: Vec::new(), start: 0, pos: 0, at: At::Seek, scanned: false, max, dropped: 0 }
    }

    /// Take `data`; `frame` gets each whole picture, in order.
    pub fn push(&mut self, data: &[u8], frame: &mut impl FnMut(&[u8])) {
        self.buf.extend_from_slice(data);
        loop {
            match self.step() {
                Step::More => break,
                Step::Again => {}
                Step::Picture(end) => {
                    frame(&self.buf[self.start..end]);
                    self.start = end;
                    self.pos = end;
                    self.at = At::Seek;
                }
            }
            // A picture that outgrew the limit is dropped, and seeking
            // goes on after what it walked (from its start + 1, a chain
            // of starts would each walk up to the limit again).
            if self.at != At::Seek && self.pos - self.start > self.max {
                self.drop_oversized();
            }
        }
        if self.at != At::Seek && self.buf.len() - self.start > self.max {
            self.drop_oversized();
            // What is left of the segment it claimed is not searched.
        }
        // Seeking keeps only the tail that could start a picture.
        if self.at == At::Seek {
            self.start = self.buf.len().saturating_sub(2).max(self.start);
            self.pos = self.start;
        }
        if self.start > 0 {
            self.buf.drain(..self.start);
            self.pos -= self.start;
            self.start = 0;
        }
    }

    fn drop_oversized(&mut self) {
        self.dropped += 1;
        self.start = self.pos.max(self.start + 1);
        self.pos = self.start;
        self.at = At::Seek;
    }

    /// Drop the picture started at `start` and look for the next start
    /// after it.
    fn resync(&mut self) {
        self.start += 1;
        self.pos = self.start;
        self.at = At::Seek;
    }

    fn step(&mut self) -> Step {
        let b = &self.buf;
        match self.at {
            At::Seek => {
                let Some(i) = b[self.pos..].windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]) else {
                    self.pos = b.len().saturating_sub(2).max(self.pos);
                    return Step::More;
                };
                self.start = self.pos + i;
                self.pos = self.start + 2;
                self.at = At::Marker;
                self.scanned = false;
                Step::Again
            }
            At::Marker => {
                // `FF`, fill `FF`s, then the marker code.
                let mut i = self.pos;
                if i >= b.len() {
                    return Step::More;
                }
                if b[i] != 0xFF {
                    self.dropped += 1;
                    self.resync();
                    return Step::Again;
                }
                while i < b.len() && b[i] == 0xFF {
                    i += 1;
                }
                let Some(&code) = b.get(i) else {
                    // Resume at the last fill byte, not the first.
                    self.pos = i - 1;
                    return Step::More;
                };
                match code {
                    0xD9 if self.scanned => Step::Picture(i + 1),
                    // An end before any scan, or a second start: broken.
                    0xD9 | 0xD8 | 0x00 => {
                        self.dropped += 1;
                        self.resync();
                        Step::Again
                    }
                    // Markers without a length.
                    0x01 | 0xD0..=0xD7 => {
                        self.pos = i + 1;
                        Step::Again
                    }
                    _ => {
                        let Some(len) = b.get(i + 1..i + 3).map(|l| usize::from(l[0]) << 8 | usize::from(l[1])) else {
                            self.pos = i - 1;
                            return Step::More;
                        };
                        if len < 2 {
                            self.dropped += 1;
                            self.resync();
                            return Step::Again;
                        }
                        let next = i + 1 + len;
                        if next > b.len() {
                            // Wait for the whole segment (bounded by
                            // `max` in `push`).
                            self.pos = i - 1;
                            return Step::More;
                        }
                        self.pos = next;
                        if code == 0xDA {
                            self.at = At::Scan;
                            self.scanned = true;
                        }
                        Step::Again
                    }
                }
            }
            At::Scan => {
                // The scan ends at an `FF` that is neither stuffed
                // (`FF 00`), a restart (`FF D0`..`FF D7`) nor fill.
                let mut i = self.pos;
                loop {
                    let Some(off) = b[i..].iter().position(|&x| x == 0xFF) else {
                        self.pos = b.len();
                        return Step::More;
                    };
                    let f = i + off;
                    let mut j = f + 1;
                    while j < b.len() && b[j] == 0xFF {
                        j += 1;
                    }
                    let Some(&next) = b.get(j) else {
                        // Resume at the last `FF` of the run.
                        self.pos = j - 1;
                        return Step::More;
                    };
                    if next == 0x00 || (0xD0..=0xD7).contains(&next) {
                        i = j + 1;
                        continue;
                    }
                    self.pos = j - 1;
                    self.at = At::Marker;
                    return Step::Again;
                }
            }
        }
    }
}

enum Step {
    More,
    Again,
    Picture(usize),
}

/// Cuts fixed-size frames out of a byte stream.
pub struct Raw {
    buf: Vec<u8>,
    size: usize,
}

impl Raw {
    pub fn new(size: usize) -> Raw {
        Raw { buf: Vec::with_capacity(size), size: size.max(1) }
    }

    /// Take `data`; `frame` gets each whole frame, in order.
    pub fn push(&mut self, mut data: &[u8], frame: &mut impl FnMut(&[u8])) {
        while !data.is_empty() {
            if self.buf.is_empty() && data.len() >= self.size {
                frame(&data[..self.size]);
                data = &data[self.size..];
                continue;
            }
            let take = (self.size - self.buf.len()).min(data.len());
            self.buf.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.buf.len() == self.size {
                frame(&self.buf);
                self.buf.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small but real JPEG (libjpeg-turbo's test picture).
    fn jpeg() -> Vec<u8> {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/libjpeg-turbo/testimages/testorig.jpg")).unwrap()
    }

    fn split(m: &mut Mjpeg, data: &[u8], chunk: usize) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for c in data.chunks(chunk.max(1)) {
            m.push(c, &mut |f| out.push(f.to_vec()));
        }
        out
    }

    /// `n` pictures as an MJPEG-over-HTTP body (multipart parts).
    fn multipart(pics: &[&[u8]]) -> Vec<u8> {
        let mut s = Vec::new();
        for p in pics {
            s.extend_from_slice(b"--image-boundary\r\nContent-Type: image/jpeg\r\nContent-Length: ");
            s.extend_from_slice(p.len().to_string().as_bytes());
            s.extend_from_slice(b"\r\n\r\n");
            s.extend_from_slice(p);
            s.extend_from_slice(b"\r\n\r\n");
        }
        s
    }

    #[test]
    fn multipart_in_any_chunking() {
        let j = jpeg();
        let body = multipart(&[&j, &j, &j]);
        for chunk in [1, 2, 3, 7, 100, 4096, body.len()] {
            let mut m = Mjpeg::new(MAX_JPEG);
            let frames = split(&mut m, &body, chunk);
            assert_eq!(frames.len(), 3, "chunk {chunk}");
            assert!(frames.iter().all(|f| *f == j), "chunk {chunk}");
            assert_eq!(m.dropped, 0);
        }
    }

    #[test]
    fn back_to_back_as_ffmpeg_writes() {
        let j = jpeg();
        let mut body = j.clone();
        body.extend_from_slice(&j);
        let mut m = Mjpeg::new(MAX_JPEG);
        let frames = split(&mut m, &body, 1000);
        assert_eq!(frames, vec![j.clone(), j]);
    }

    #[test]
    fn every_test_picture_splits_whole() {
        // Baseline, progressive (several scans, tables between them),
        // arithmetic-coded and 12-bit pictures.
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/libjpeg-turbo/testimages");
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_none_or(|x| x != "jpg") {
                continue;
            }
            let j = std::fs::read(&p).unwrap();
            let mut m = Mjpeg::new(MAX_JPEG);
            let frames = split(&mut m, &multipart(&[&j, &j]), 1000);
            assert_eq!(frames, vec![j.clone(), j], "{}", p.display());
            n += 1;
        }
        assert!(n >= 3);
        // Progressive, 10 scans (`jpegtran -progressive testorig.jpg`).
        let j = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../paneld-ui/tests/progressive.jpg")).unwrap();
        for chunk in [1, 5, 999] {
            let mut m = Mjpeg::new(MAX_JPEG);
            assert_eq!(split(&mut m, &multipart(&[&j, &j]), chunk), vec![j.clone(), j.clone()], "chunk {chunk}");
        }
        let mut d = paneld_ui::jpeg::Decoder::new().unwrap();
        let f = d.decode(&j, (0, 0), paneld_ui::jpeg::PixelFormat::Xrgb8888, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (227, 149));
    }

    #[test]
    fn the_pictures_decode() {
        let j = jpeg();
        let mut m = Mjpeg::new(MAX_JPEG);
        let frames = split(&mut m, &multipart(&[&j]), 512);
        let mut d = paneld_ui::jpeg::Decoder::new().unwrap();
        let f = d.decode(&frames[0], (0, 0), paneld_ui::jpeg::PixelFormat::Xrgb8888, u64::MAX).unwrap();
        assert_eq!((f.width, f.height), (227, 149));
    }

    #[test]
    fn an_end_marker_inside_a_segment_does_not_end_the_picture() {
        // An APP1 segment (EXIF) holding a whole thumbnail JPEG, end
        // marker and all, right after the start.
        let j = jpeg();
        let thumb: &[u8] = &[0xFF, 0xD8, 0xFF, 0xD9];
        let len = (2 + thumb.len()) as u16;
        let mut pic = vec![0xFF, 0xD8, 0xFF, 0xE1];
        pic.extend_from_slice(&len.to_be_bytes());
        pic.extend_from_slice(thumb);
        pic.extend_from_slice(&j[2..]);
        let mut m = Mjpeg::new(MAX_JPEG);
        let frames = split(&mut m, &pic, 64);
        assert_eq!(frames, vec![pic]);
    }

    #[test]
    fn a_cut_picture_is_skipped_and_the_next_one_found() {
        let j = jpeg();
        let mut body = j[..j.len() / 2].to_vec();
        body.extend_from_slice(b"\r\n--b\r\n\r\n");
        body.extend_from_slice(&j);
        let mut m = Mjpeg::new(MAX_JPEG);
        let frames = split(&mut m, &body, 333);
        assert_eq!(frames.last(), Some(&j));
        assert!(m.dropped >= 1);
    }

    #[test]
    fn a_picture_past_the_limit_is_dropped_and_memory_stays_bounded() {
        let j = jpeg();
        let mut m = Mjpeg::new(1000);
        // A picture that never ends: endless scan data.
        let mut body = j[..700].to_vec();
        body.extend(std::iter::repeat_n(0x11, 50_000));
        let frames = split(&mut m, &body, 4096);
        assert!(frames.is_empty());
        assert!(m.dropped >= 1);
        assert!(m.buf.len() <= 1000 + 4096);
        // Garbage with no start at all keeps 2 bytes.
        let mut m = Mjpeg::new(MAX_JPEG);
        split(&mut m, &vec![0x41; 100_000], 4096);
        assert!(m.buf.len() <= 2);
    }

    #[test]
    fn after_an_oversized_picture_the_next_one_is_found() {
        let j = jpeg();
        let mut body = j[..700].to_vec();
        body.extend(std::iter::repeat_n(0x11, 20_000));
        body.extend_from_slice(b"\r\n--b\r\n\r\n");
        body.extend_from_slice(&j);
        for chunk in [1, 100, 4096, body.len()] {
            let mut m = Mjpeg::new(10_000);
            assert_eq!(split(&mut m, &body, chunk), vec![j.clone()], "chunk {chunk}");
            assert_eq!(m.dropped, 1, "chunk {chunk}");
        }
    }

    #[test]
    fn garbage_never_panics() {
        // Every prefix of a picture, and bytes made to look like
        // markers.
        let j = jpeg();
        for n in 0..j.len().min(800) {
            let mut m = Mjpeg::new(MAX_JPEG);
            split(&mut m, &j[..n], 17);
        }
        let mut seed = 0x1234_5678u32;
        let mut noise = Vec::new();
        for _ in 0..200_000 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            noise.push(match seed % 7 {
                0 => 0xFF,
                1 => 0xD8,
                2 => 0xD9,
                3 => 0xDA,
                _ => (seed >> 8) as u8,
            });
        }
        let mut m = Mjpeg::new(64 * 1024);
        split(&mut m, &noise, 1500);
        assert!(m.buf.len() <= 64 * 1024 + 1500);
    }

    #[test]
    fn hostile_input_costs_linear_time() {
        // Runs of `FF` inside a picture's scan and between markers, fed
        // in small pieces, and floods of tiny "pictures": each byte is
        // looked at a bounded number of times.
        let j = jpeg();
        let sos = j.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        let seg = usize::from(j[sos + 2]) << 8 | usize::from(j[sos + 3]);
        let mut in_scan = j[..sos + 2 + seg].to_vec();
        in_scan.extend(std::iter::repeat_n(0xFF, 4 << 20));
        let mut at_marker = j[..20].to_vec();
        at_marker.extend(std::iter::repeat_n(0xFF, 4 << 20));
        let tiny: Vec<u8> = std::iter::repeat_n([0xFF, 0xD8, 0xFF, 0xD9], 1 << 18).flatten().collect();
        // Every offset a start with an endless chain of comments.
        let chain: Vec<u8> = std::iter::repeat_n([0xFF, 0xD8, 0xFF, 0xFE, 0x00, 0x04], 3 << 20).flatten().collect();
        for body in [in_scan, at_marker, tiny, chain] {
            let t = std::time::Instant::now();
            let mut m = Mjpeg::new(MAX_JPEG);
            let mut n = 0;
            for c in body.chunks(4096) {
                m.push(c, &mut |_| n += 1);
            }
            assert_eq!(n, 0, "no picture in it");
            assert!(t.elapsed() < std::time::Duration::from_secs(2), "{:?}", t.elapsed());
        }
    }

    #[test]
    fn raw_frames_in_any_chunking() {
        let data: Vec<u8> = (0..30u8).collect();
        for chunk in [1, 4, 10, 11, 30] {
            let mut r = Raw::new(10);
            let mut out = Vec::new();
            for c in data.chunks(chunk) {
                r.push(c, &mut |f| out.push(f.to_vec()));
            }
            assert_eq!(out.len(), 3, "chunk {chunk}");
            assert_eq!(out[1], (10..20u8).collect::<Vec<_>>());
        }
    }
}
