//! Video sources (ADR 0026): a source with `parse = mjpeg` or
//! `parse = raw`. Its command writes frames to stdout; a reader splits
//! them off ([`crate::frames`]) into the source's slot, a decoder
//! thread decodes the newest and fits it to the `video` block that
//! shows it (`paneld_ui::video`). The command runs only while a page
//! that shows the source is on screen and the screen is awake.
//!
//! `stream = true`: one long-running command, restarted with backoff
//! when it ends. `poll = <interval>`: the command runs again every
//! interval (a camera's snapshot URL); each run's last picture counts.
//!
//! The source's value is `{width, height}`, the size of its pictures
//! as they come; `ok` turns false when the command cannot start, a
//! stream stops or sends no frame for `timeout`, or pictures do not
//! decode.

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use paneld_config::parse::Block;
use paneld_config::value::parse_duration;
use paneld_ui::video::{self as uv, Frame, PixelFormat, RawFormat, Slot};
use paneld_ui::{Context, Value, WakingSender as Sender};

use crate::frames;
use crate::runner;
use crate::sources::{not_ok, Run, SourceUpdate};

/// How a video source's output is cut into frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mjpeg,
    Raw { width: u32, height: u32, format: RawFormat },
}

/// A video source as configured.
#[derive(Debug, Clone)]
pub struct Spec {
    pub format: Format,
    /// The most frames a second decoded (none: as many as are drawn).
    pub fps: Option<u32>,
    /// `poll`: run every interval; none: a stream.
    pub poll: Option<Duration>,
    /// A stream: no frame for this long turns `ok` false. A poll: the
    /// longest a run may take.
    pub timeout: Duration,
    /// `active = visible` (`paneld check` requires it).
    pub when_visible: bool,
}

/// Without `timeout`, a stream that sends nothing for this long is
/// reported (a server that resends its last frame, as many MJPEG
/// servers do every second, never is).
const STALL: Duration = Duration::from_secs(10);

/// What a reader keeps of the command's stderr, for the error shown.
const STDERR_TAIL: usize = 2048;

fn key<'a>(b: &'a Block, k: &str) -> Option<&'a str> {
    b.items.iter().rev().find_map(|it| match it {
        paneld_config::parse::Item::Assign(a) => match &a.target {
            paneld_config::parse::AssignTarget::Simple { key } if key.text == k => Some(a.value.text.trim()),
            _ => None,
        },
        _ => None,
    })
}

/// True for a source whose `parse` is `mjpeg` or `raw`.
pub fn is_video(b: &Block) -> bool {
    matches!(key(b, "parse"), Some("mjpeg" | "raw"))
}

/// The video source `b` as configured; an error for what `paneld
/// check` refuses.
pub fn spec(b: &Block, default_timeout: Duration) -> Result<Spec, String> {
    let format = match key(b, "parse") {
        Some("mjpeg") => Format::Mjpeg,
        Some("raw") => {
            let dim = |k: &str| -> Result<u32, String> {
                key(b, k)
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|v| (1..=8192).contains(v))
                    .ok_or_else(|| format!("`parse = raw` needs `{k}` (1 to 8192)"))
            };
            let format = key(b, "format")
                .and_then(RawFormat::parse)
                .ok_or_else(|| format!("`parse = raw` needs `format` ({})", RawFormat::NAMES.join(", ")))?;
            let (width, height) = (dim("width")?, dim("height")?);
            // The image limit's ceiling (`paneld check` holds it to the
            // screen's): a larger frame would only be buffered to be refused.
            if u64::from(width) * u64::from(height) > 1 << 20 {
                return Err(format!("a {width}x{height} frame is larger than can be shown"));
            }
            Format::Raw { width, height, format }
        }
        _ => return Err("not a video source".into()),
    };
    let fps = match key(b, "fps") {
        Some(v) => Some(v.parse::<u32>().ok().filter(|n| (1..=60).contains(n)).ok_or("`fps` is 1 to 60")?),
        None => None,
    };
    let poll = match key(b, "poll") {
        Some(v) => Some(parse_duration(v).filter(|d| !d.is_zero()).ok_or_else(|| format!("bad `poll` `{v}`"))?),
        None => None,
    };
    let stream = key(b, "stream") == Some("true");
    if stream == poll.is_some() {
        return Err("a video source needs `stream = true` or `poll`, not both".into());
    }
    let timeout = match key(b, "timeout") {
        Some(v) => parse_duration(v).filter(|d| !d.is_zero()).ok_or_else(|| format!("bad `timeout` `{v}`"))?,
        None if poll.is_some() => default_timeout,
        None => STALL,
    };
    Ok(Spec { format, fps, poll, timeout, when_visible: key(b, "active") == Some("visible") })
}

/// What the worker and the decoder of one source share about its
/// health, so `ok` has one owner: true only once a frame decoded.
struct Health {
    /// `ok` is false on the page (or was never set true).
    down: AtomicBool,
    /// Whole frames the reader split off, for stall detection.
    frames_in: AtomicU64,
}

/// Start video source `name`'s worker and decoder threads; they end
/// with `shutdown`.
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    block: Block,
    name: String,
    spec: Spec,
    tx: Sender<SourceUpdate>,
    ctx: Context,
    shutdown: Arc<AtomicBool>,
    pgids: Arc<Mutex<Vec<runner::Pid>>>,
    cwd: std::path::PathBuf,
) {
    let slot = uv::slot(&name);
    // What an earlier config's run left is not this one's.
    slot.rest();
    let health = Arc::new(Health { down: AtomicBool::new(true), frames_in: AtomicU64::new(0) });
    {
        let (slot, n, tx, shutdown, health) = (slot.clone(), name.clone(), tx.clone(), shutdown.clone(), health.clone());
        let (format, fps) = (spec.format, spec.fps);
        let spawned = thread::Builder::new()
            .name(format!("video:{name}"))
            .spawn(move || decode_loop(&slot, &n, format, fps, &tx, &shutdown, &health));
        if let Err(e) = spawned {
            eprintln!("paneld: source `{name}`: no decoder thread: {e}");
            return;
        }
    }
    let n = name.clone();
    let spawned = thread::Builder::new()
        .name(format!("source:{name}"))
        .spawn(move || run_loop(block, name, spec, slot, health, tx, ctx, shutdown, pgids, cwd));
    if let Err(e) = spawned {
        eprintln!("paneld: source `{n}`: no worker thread: {e}");
    }
}

fn status(name: &str, ok: Result<(), String>) -> SourceUpdate {
    let value = match ok {
        Ok(()) => Value::Map(BTreeMap::from([("ok".to_string(), Value::Bool(true)), ("error".to_string(), Value::String(String::new()))])),
        Err(e) => not_ok(&e),
    };
    SourceUpdate { name: name.to_string(), value, status: true, started: Instant::now(), began: false }
}

/// `ok` turns false with `why` (once per change, by either thread).
fn report_down(name: &str, health: &Health, tx: &Sender<SourceUpdate>, why: String) -> bool {
    health.down.store(true, Ordering::SeqCst);
    tx.send(status(name, Err(why))).is_ok()
}

/// At most one line per 10s for one kind of trouble, with how many
/// were not logged.
struct RateLog {
    last: Option<Instant>,
    quiet: u64,
}

impl RateLog {
    const fn new() -> RateLog {
        RateLog { last: None, quiet: 0 }
    }

    fn log(&mut self, line: impl FnOnce(u64) -> String) {
        if self.last.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            self.quiet += 1;
            return;
        }
        eprintln!("{}", line(self.quiet));
        self.quiet = 0;
        self.last = Some(Instant::now());
    }
}

/// Sleep `d`, or less: until the source is hidden (with `when_visible`)
/// or shut down. False when it should stop waiting for that reason.
fn wait_shown(name: &str, when_visible: bool, d: Duration, shutdown: &AtomicBool) -> bool {
    let until = Instant::now() + d;
    loop {
        if shutdown.load(Ordering::SeqCst) {
            return false;
        }
        let (shown, generation) = crate::visible::is_shown(name);
        if when_visible && !shown {
            return false;
        }
        if Instant::now() >= until {
            return true;
        }
        crate::visible::wait(until.min(Instant::now() + Duration::from_secs(1)), generation);
    }
}

/// How one run of the command ended.
enum Ended {
    /// Shut down, or hidden: no error.
    Stopped,
    /// Exited (or killed: its timeout, a stall), with what it showed.
    Exited { frames: u64, failed: Option<String>, ran: Duration },
}

#[allow(clippy::too_many_arguments)]
fn run_loop(
    block: Block,
    name: String,
    spec: Spec,
    slot: Arc<Slot>,
    health: Arc<Health>,
    tx: Sender<SourceUpdate>,
    ctx: Context,
    shutdown: Arc<AtomicBool>,
    pgids: Arc<Mutex<Vec<runner::Pid>>>,
    cwd: std::path::PathBuf,
) {
    const FLOOR: Duration = Duration::from_secs(1);
    const CEILING: Duration = Duration::from_secs(60);
    let mask = crate::secrets::Mask::from_ctx(&ctx);
    let mut ctx = ctx;
    crate::remotes::bind(&block, &mut ctx);
    let mut delay = spec.poll.unwrap_or(FLOOR);
    let ceiling = spec.poll.map_or(CEILING, |p| p.max(Duration::from_secs(300)));
    let mut next = Instant::now();
    let mut rested = true;
    let mut restarts = RateLog::new();
    while !shutdown.load(Ordering::SeqCst) {
        let (shown, generation) = crate::visible::is_shown(&name);
        if spec.when_visible && !shown {
            // Hidden: nothing runs, and what was held for it goes,
            // until it is shown again (a page change and a shutdown
            // wake this at once).
            if !rested {
                slot.rest();
                rested = true;
                // Not running: `ok` false with no error ("connecting"),
                // until a picture decodes again.
                if !health.down.load(Ordering::SeqCst) && !report_down(&name, &health, &tx, String::new()) {
                    return;
                }
            }
            crate::visible::wait(Instant::now() + Duration::from_secs(3600), generation);
            continue;
        }
        if Instant::now() < next {
            if !wait_shown(&name, spec.when_visible, next - Instant::now(), &shutdown) {
                // Hidden meanwhile: shown again, it runs at once.
                next = Instant::now();
            }
            continue;
        }
        rested = false;
        let ended = run_once(&block, &name, &spec, &slot, &health, &mut ctx, &shutdown, &pgids, &cwd, &mask);
        let Ended::Exited { frames, failed, ran } = ended else {
            next = Instant::now();
            continue;
        };
        if spec.poll.is_some() {
            // A run that gave a picture: the decoder says so. One that
            // did not turns `ok` false.
            match failed.or_else(|| (frames == 0).then(|| "no picture in the output".to_string())) {
                Some(e) => {
                    if !report_down(&name, &health, &tx, e) {
                        return;
                    }
                    delay = (delay * 2).min(ceiling);
                }
                None => delay = spec.poll.unwrap_or(FLOOR),
            }
        } else {
            if frames > 0 && ran >= CEILING {
                delay = FLOOR;
            }
            let why = failed.unwrap_or_else(|| "the stream stopped".into());
            restarts.log(|q| format!("paneld: source `{name}`: {why}; restarting in {delay:?} ({q} more not logged)"));
            if !report_down(&name, &health, &tx, format!("{why}; restarting")) {
                return;
            }
        }
        next = Instant::now() + delay;
        if spec.poll.is_none() {
            delay = (delay * 2).min(ceiling);
        }
    }
}

/// SIGTERM the command's group, and SIGKILL it if it is still there
/// after 2s; then reap it.
fn stop_child(child: &mut std::process::Child, pid: runner::Pid) -> Option<i32> {
    runner::kill_group(pid, runner::Signal::SIGTERM);
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.code(),
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                runner::kill_group(pid, runner::Signal::SIGKILL);
                return child.wait().ok().and_then(|s| s.code());
            }
            Err(_) => return None,
        }
    }
}

/// Run the command once: until it exits, stalls, times out, is
/// hidden, or shut down.
#[allow(clippy::too_many_arguments)]
fn run_once(
    block: &Block,
    name: &str,
    spec: &Spec,
    slot: &Arc<Slot>,
    health: &Health,
    ctx: &mut Context,
    shutdown: &AtomicBool,
    pgids: &Arc<Mutex<Vec<runner::Pid>>>,
    cwd: &std::path::Path,
    mask: &crate::secrets::Mask,
) -> Ended {
    crate::clock::insert(ctx);
    let started = Instant::now();
    let fail = |e: String| Ended::Exited { frames: 0, failed: Some(mask.apply(&e)), ran: started.elapsed() };
    let request = match crate::remotes::request(block, ctx, Duration::from_secs(10), true) {
        Ok(Some(r)) => r,
        Ok(None) => return fail("missing `run`".into()),
        Err(e) => return fail(e),
    };
    let env_pairs: Vec<(String, String)> = crate::sources::collect_env(block)
        .into_iter()
        .map(|(k, raw, span)| (k, paneld_ui::interpolate(&raw, span.file, span.start, ctx)))
        .collect();
    let opts = runner::Opts {
        timeout: Duration::MAX,
        max_bytes: usize::MAX,
        kind: runner::Kind::Source,
        name,
        cwd: Some(cwd),
        env: &env_pairs,
        stdin: request.stdin.as_deref(),
    };
    let mut command = match runner::prepared_command(&request.argv, &opts) {
        Ok(c) => c,
        Err(e) => return fail(e.to_string()),
    };
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return fail(format!("spawn: {e}")),
    };
    let _run = Run::start(name, None);
    let pid = runner::Pid::from_raw(child.id() as i32);
    pgids.lock().unwrap_or_else(|e| e.into_inner()).push(pid);
    if let (Some(data), Some(mut pipe)) = (request.stdin.clone(), child.stdin.take()) {
        thread::spawn(move || {
            use std::io::Write;
            let _ = pipe.write_all(&data);
        });
    }
    let tail = Arc::new(Mutex::new(Vec::<u8>::new()));
    let err_reader = child.stderr.take().map(|mut e| {
        let tail = tail.clone();
        thread::spawn(move || {
            let mut chunk = [0u8; 1024];
            while let Ok(n) = e.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let mut t = tail.lock().unwrap_or_else(|e| e.into_inner());
                t.extend_from_slice(&chunk[..n]);
                let over = t.len().saturating_sub(STDERR_TAIL);
                t.drain(..over);
            }
        })
    });
    let before = health.frames_in.load(Ordering::SeqCst);
    let reader = child.stdout.take().map(|out| {
        let (slot, format, name) = (slot.clone(), spec.format, name.to_string());
        let counter = Arc::new(AtomicU64::new(0));
        let c2 = counter.clone();
        (counter, thread::spawn(move || read_frames(out, format, &slot, &c2, &name)))
    });
    let counter = reader.as_ref().map(|(c, _)| c.clone()).unwrap_or_default();

    let mut stopped = false;
    let mut why: Option<String> = None;
    let mut last_count = 0;
    let mut last_frame = Instant::now();
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        if !wait_shown(name, spec.when_visible, Duration::from_millis(500), shutdown) {
            stopped = true;
            break;
        }
        let count = counter.load(Ordering::SeqCst);
        health.frames_in.store(before + count, Ordering::SeqCst);
        if count != last_count {
            last_count = count;
            last_frame = Instant::now();
        }
        match spec.poll {
            Some(_) if started.elapsed() >= spec.timeout => {
                why = Some(format!("timed out after {:?}", spec.timeout));
                break;
            }
            // A stream that sends nothing: stopped and started again.
            None if last_frame.elapsed() >= spec.timeout => {
                why = Some(format!("no frame for {:?}", spec.timeout));
                break;
            }
            _ => {}
        }
    }
    let code = stop_child(&mut child, pid);
    pgids.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p.as_raw() != pid.as_raw());
    if let Some((_, r)) = reader {
        let _ = r.join();
    }
    if let Some(r) = err_reader {
        let _ = r.join();
    }
    if stopped {
        return Ended::Stopped;
    }
    let frames = counter.load(Ordering::SeqCst);
    health.frames_in.store(before + frames, Ordering::SeqCst);
    let failed = why.or_else(|| {
        (code != Some(0)).then(|| {
            let t = tail.lock().unwrap_or_else(|e| e.into_inner());
            let text = String::from_utf8_lossy(&t);
            let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            match code {
                Some(c) if last.is_empty() => format!("exit {c}"),
                Some(c) => format!("exit {c}: {last}"),
                None if last.is_empty() => "killed".to_string(),
                None => last,
            }
        })
    });
    // A poll that exits 0 with a picture is fine; a stream's exit is
    // reported by the caller even when it was clean.
    let failed = failed.filter(|_| !(spec.poll.is_some() && code == Some(0) && frames > 0));
    Ended::Exited { frames, failed: failed.map(|f| mask.apply(&f)), ran: started.elapsed() }
}

/// Split the command's stdout into frames for the slot. Each frame is
/// copied into a buffer of the reader's own (outside the slot's lock),
/// then swapped in.
fn read_frames(mut out: impl Read, format: Format, slot: &Slot, count: &AtomicU64, name: &str) {
    let mut chunk = vec![0u8; 64 * 1024];
    let mut fill = Vec::new();
    let mut put = |f: &[u8]| {
        fill.clear();
        fill.extend_from_slice(f);
        slot.put(&mut fill);
        count.fetch_add(1, Ordering::SeqCst);
    };
    let mut mjpeg = frames::Mjpeg::new(frames::MAX_JPEG);
    let mut raw = match format {
        Format::Raw { width, height, format } => Some(frames::Raw::new(width as usize * height as usize * format.bytes())),
        Format::Mjpeg => None,
    };
    let mut dropped_log = RateLog::new();
    let mut seen_dropped = 0;
    loop {
        let n = match out.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        match raw.as_mut() {
            Some(r) => r.push(&chunk[..n], &mut put),
            None => {
                mjpeg.push(&chunk[..n], &mut put);
                if mjpeg.dropped > seen_dropped {
                    seen_dropped = mjpeg.dropped;
                    dropped_log.log(|_| format!("paneld: source `{name}`: {seen_dropped} broken or oversized picture(s) dropped so far"));
                }
            }
        }
    }
}

/// Decode (or convert) the newest frame and fit it to the block, as
/// fast as the screen draws them, at most `fps` a second. Sleeps while
/// nothing comes; frees its buffers when the source is hidden.
/// `PANELD_PERF`: one line per source every 5 s while frames come,
/// `perf video name= in= taken= same= decoded= decode_ms= fit_ms= size=`.
struct Perf {
    since: Instant,
    frames_in: u64,
    taken: u64,
    same: u64,
    decoded: u64,
    decode: Duration,
    fit: Duration,
    size: ((u32, u32), (u32, u32)),
}

impl Perf {
    fn new(health: &Health) -> Perf {
        Perf {
            since: Instant::now(),
            frames_in: health.frames_in.load(Ordering::SeqCst),
            taken: 0,
            same: 0,
            decoded: 0,
            decode: Duration::ZERO,
            fit: Duration::ZERO,
            size: ((0, 0), (0, 0)),
        }
    }

    fn report(&mut self, name: &str, health: &Health) {
        let el = self.since.elapsed();
        if el < Duration::from_secs(5) {
            return;
        }
        let frames_in = health.frames_in.load(Ordering::SeqCst);
        if self.taken > 0 {
            let per_s = |n: u64| n as f64 / el.as_secs_f64();
            let ms = |d: Duration| if self.decoded == 0 { 0.0 } else { d.as_secs_f64() * 1000.0 / self.decoded as f64 };
            let ((fw, fh), (sw, sh)) = self.size;
            eprintln!(
                "perf video name={name} in={:.1}/s taken={:.1}/s same={:.1}/s decoded={:.1}/s decode_ms={:.2} fit_ms={:.2} size={fw}x{fh}->{sw}x{sh}",
                per_s(frames_in.saturating_sub(self.frames_in)),
                per_s(self.taken),
                per_s(self.same),
                per_s(self.decoded),
                ms(self.decode),
                ms(self.fit),
            );
        }
        *self = Perf { since: Instant::now(), frames_in, ..Perf::new(health) };
    }
}

fn decode_loop(slot: &Slot, name: &str, format: Format, fps: Option<u32>, tx: &Sender<SourceUpdate>, shutdown: &AtomicBool, health: &Health) {
    let Some(mut decoder) = paneld_ui::jpeg::Decoder::new() else {
        eprintln!("paneld: source `{name}`: out of memory for a JPEG decoder");
        return;
    };
    let empty = || Frame { width: 0, height: 0, format: PixelFormat::Xrgb8888, data: Vec::new() };
    let mut input = Vec::new();
    let mut seen = 0;
    let mut rested = slot.rested();
    let mut decoded = empty();
    let mut size: Option<(u32, u32)> = None;
    // The last frame shown: its bytes' hash and what it was made for.
    let mut last_shown: Option<(u64, Option<uv::Target>)> = None;
    let mut errors = 0u32;
    let mut error_log = RateLog::new();
    let mut last = Instant::now() - Duration::from_secs(1);
    let gap = fps.map(|f| Duration::from_millis(1000 / u64::from(f)));
    let mut perf = paneld_ui::perf::on().then(|| Perf::new(health));
    loop {
        if let Some(p) = perf.as_mut() {
            p.report(name, health);
        }
        if let Some(gap) = gap {
            let since = last.elapsed();
            if since < gap {
                thread::sleep(gap - since);
            }
        }
        let target = match slot.next_input(seen, &mut rested, &mut input, shutdown) {
            uv::Wake::Stop => return,
            uv::Wake::Rest => {
                input = Vec::new();
                decoded = empty();
                last_shown = None;
                continue;
            }
            uv::Wake::Frame(seq, target) => {
                seen = seq;
                if let Some(p) = perf.as_mut() {
                    p.taken += 1;
                }
                target
            }
        };
        // The same bytes made for the same block (a server resending
        // its last frame): nothing new to show.
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            input.hash(&mut h);
            h.finish()
        };
        // (Not while `ok` is false: the frame that says it is back.)
        if last_shown == Some((hash, target)) && !health.down.load(Ordering::SeqCst) {
            if let Some(p) = perf.as_mut() {
                p.same += 1;
            }
            continue;
        }
        let t0 = Instant::now();
        let max = uv::max_pixels();
        if decoded.data.capacity() == 0 {
            decoded.data = slot.spare_buffer();
        }
        let got = match format {
            Format::Mjpeg => decoder.decode_into(
                &input,
                |w, h| {
                    // Smaller still when the scale it needs would be
                    // past the pixel limit.
                    let mut n = uv::decode_eighths(w, h, target);
                    while n > 1 && (u64::from(w) * u64::from(n) / 8) * (u64::from(h) * u64::from(n) / 8) > max {
                        n /= 2;
                    }
                    n
                },
                PixelFormat::Xrgb8888,
                max,
                &mut decoded,
            ),
            Format::Raw { width, height, format } => {
                if u64::from(width) * u64::from(height) > max {
                    Err(format!("{width}x{height} is too large to show"))
                } else if uv::raw_to_xrgb(format, width, height, &input, &mut decoded) {
                    Ok((width, height))
                } else {
                    Err("a frame of the wrong size".into())
                }
            }
        };
        let full = match got {
            Ok(full) => full,
            Err(e) => {
                errors += 1;
                error_log.log(|q| format!("paneld: source `{name}`: a picture did not decode: {e} ({q} more not logged)"));
                // A few in a row: the source sends something else.
                if errors == 3 && !report_down(name, health, tx, format!("pictures do not decode: {e}")) {
                    return;
                }
                continue;
            }
        };
        errors = 0;
        let t1 = Instant::now();
        let mut fitted = Frame { data: slot.spare_buffer(), ..empty() };
        let shown = if uv::fit_frame(&decoded, target, &mut fitted).is_some() {
            fitted
        } else {
            slot.recycle(std::mem::take(&mut fitted.data));
            std::mem::replace(&mut decoded, empty())
        };
        if let Some(p) = perf.as_mut() {
            p.decoded += 1;
            p.decode += t1 - t0;
            p.fit += t1.elapsed();
            p.size = (full, (shown.width, shown.height));
        }
        slot.publish(shown, rested);
        last_shown = Some((hash, target));
        last = Instant::now();
        // `ok` (and the size) as frames decode again.
        let was_down = health.down.swap(false, Ordering::SeqCst);
        if size != Some(full) || was_down {
            size = Some(full);
            let value = Value::Map(BTreeMap::from([
                (
                    "value".to_string(),
                    Value::Map(BTreeMap::from([
                        ("width".to_string(), Value::Int(i64::from(full.0))),
                        ("height".to_string(), Value::Int(i64::from(full.1))),
                    ])),
                ),
                ("ok".to_string(), Value::Bool(true)),
                ("error".to_string(), Value::String(String::new())),
            ]));
            if tx.send(SourceUpdate { name: name.to_string(), value, status: false, started: Instant::now(), began: false }).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(src: &str) -> Block {
        let mut map = paneld_config::SourceMap::new();
        let id = map.add(std::path::PathBuf::from("t.conf"), src.to_string());
        let (toks, _) = paneld_config::lex::tokenize(id, src);
        let (d, diags) = paneld_config::parse(&toks, &map);
        assert!(diags.is_empty(), "{diags:?}");
        match d.items.into_iter().next() {
            Some(paneld_config::parse::Item::Block(b)) => b,
            _ => panic!("no block"),
        }
    }

    /// Updates from `doc`'s sources until `done` says so (or 10s).
    fn run_doc(doc: &str, mut done: impl FnMut(&SourceUpdate) -> bool) -> Vec<SourceUpdate> {
        let mut map = paneld_config::SourceMap::new();
        let id = map.add(std::path::PathBuf::from("t.conf"), doc.to_string());
        let (toks, _) = paneld_config::lex::tokenize(id, doc);
        let (d, diags) = paneld_config::parse(&toks, &map);
        assert!(diags.is_empty(), "{diags:?}");
        let (tx, rx) = std::sync::mpsc::channel();
        let h = crate::sources::spawn_pollers(&d, &Context::new(), tx, std::path::Path::new("/"), runner::AppDefaults::default());
        let mut got = Vec::new();
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if let Ok(u) = rx.recv_timeout(Duration::from_millis(100)) {
                let stop = done(&u);
                got.push(u);
                if stop {
                    break;
                }
            }
        }
        h.stop();
        got
    }

    fn size_of(u: &SourceUpdate) -> Option<(i64, i64)> {
        let Value::Map(m) = &u.value else { return None };
        let Some(Value::Map(v)) = m.get("value") else { return None };
        match (v.get("width"), v.get("height")) {
            (Some(Value::Int(w)), Some(Value::Int(h))) => Some((*w, *h)),
            _ => None,
        }
    }

    #[test]
    fn a_stream_of_pictures_gives_their_size() {
        // Multipart MJPEG as curl prints it, from a file.
        let j = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/libjpeg-turbo/testimages/testorig.jpg")).unwrap();
        let dir = std::env::temp_dir().join(format!("paneld-video-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut body = Vec::new();
        for _ in 0..3 {
            body.extend_from_slice(b"--b\r\nContent-Type: image/jpeg\r\n\r\n");
            body.extend_from_slice(&j);
            body.extend_from_slice(b"\r\n");
        }
        let file = dir.join("cam.mjpeg");
        std::fs::write(&file, &body).unwrap();
        let doc = format!(
            "source vtest_cam {{\n run = /bin/sh -c 'cat {}; sleep 5'\n stream = true\n parse = mjpeg\n}}\n",
            file.display()
        );
        let got = run_doc(&doc, |u| size_of(u).is_some());
        assert_eq!(got.iter().find_map(size_of), Some((227, 149)), "{got:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failing_snapshot_says_why() {
        let doc = "source vtest_snap {\n run = /bin/sh -c 'echo \"curl: (7) Failed to connect\" >&2; exit 7'\n poll = 1s\n parse = mjpeg\n}\n";
        let got = run_doc(doc, |u| matches!(&u.value, Value::Map(m) if m.get("ok") == Some(&Value::Bool(false))));
        let err = got
            .iter()
            .find_map(|u| match &u.value {
                Value::Map(m) => match m.get("error") {
                    Some(Value::String(e)) if !e.is_empty() => Some(e.clone()),
                    _ => None,
                },
                _ => None,
            })
            .unwrap_or_default();
        assert!(err.contains("exit 7") && err.contains("Failed to connect"), "{err}");
    }

    fn ok_of(u: &SourceUpdate) -> Option<bool> {
        match &u.value {
            Value::Map(m) => match m.get("ok") {
                Some(Value::Bool(b)) => Some(*b),
                _ => None,
            },
            _ => None,
        }
    }

    fn error_of(u: &SourceUpdate) -> String {
        match &u.value {
            Value::Map(m) => match m.get("error") {
                Some(Value::String(e)) => e.clone(),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    #[test]
    fn an_unreachable_camera_never_reads_as_ok() {
        let doc = "source vtest_down {\n run = /bin/sh -c 'echo \"curl: (7) Failed to connect\" >&2; exit 7'\n stream = true\n parse = mjpeg\n}\n";
        let mut n = 0;
        let got = run_doc(doc, |_| {
            n += 1;
            n >= 2
        });
        assert!(got.iter().all(|u| ok_of(u) != Some(true)), "{got:?}");
        assert!(got.iter().any(|u| error_of(u).contains("exit 7: curl: (7) Failed to connect")), "{got:?}");
    }

    #[test]
    fn pictures_that_do_not_decode_turn_ok_false() {
        // Frames with the shape of a JPEG (a scan, an end) that libjpeg
        // refuses.
        let doc = "source vtest_bad {\n run = /bin/sh -c 'while true; do printf \"\\377\\330\\377\\340\\000\\004xx\\377\\332\\000\\002zz\\377\\331\"; sleep 0.05; done'\n stream = true\n parse = mjpeg\n}\n";
        let got = run_doc(doc, |u| error_of(u).contains("do not decode"));
        assert!(got.iter().any(|u| error_of(u).contains("pictures do not decode")), "{got:?}");
        assert!(got.iter().all(|u| ok_of(u) != Some(true)), "{got:?}");
    }

    #[test]
    fn a_stalled_stream_is_restarted() {
        let j = concat!(env!("CARGO_MANIFEST_DIR"), "/../paneld-ui/tests/red.jpg");
        let doc = format!("source vtest_stall {{\n run = /bin/sh -c 'cat {j}; sleep 60'\n stream = true\n parse = mjpeg\n timeout = 1s\n}}\n");
        let mut oks = 0;
        let got = run_doc(&doc, |u| {
            if ok_of(u) == Some(true) {
                oks += 1;
            }
            oks >= 2
        });
        assert!(got.iter().any(|u| error_of(u).contains("no frame for 1s; restarting")), "{got:?}");
        assert_eq!(got.iter().filter(|u| ok_of(u) == Some(true)).count(), 2, "ok again after the restart: {got:?}");
    }

    #[test]
    fn raw_frames_give_their_size() {
        let doc = "source vtest_raw {\n run = /bin/sh -c 'head -c 24 /dev/zero; sleep 5'\n stream = true\n parse = raw\n width = 4\n height = 2\n format = rgb24\n}\n";
        let got = run_doc(doc, |u| size_of(u).is_some());
        assert_eq!(got.iter().find_map(size_of), Some((4, 2)), "{got:?}");
    }

    #[test]
    fn specs() {
        let t = Duration::from_secs(30);
        let s = spec(&block("source c {\n run = x\n stream = true\n parse = mjpeg\n active = visible\n}\n"), t).unwrap();
        assert_eq!(s.format, Format::Mjpeg);
        assert_eq!((s.poll, s.timeout, s.fps, s.when_visible), (None, STALL, None, true));
        let s = spec(&block("source c {\n run = x\n poll = 2s\n parse = mjpeg\n fps = 5\n}\n"), t).unwrap();
        assert_eq!((s.poll, s.timeout, s.fps), (Some(Duration::from_secs(2)), t, Some(5)));
        let s = spec(&block("source c {\n run = x\n stream = true\n parse = raw\n width = 320\n height = 240\n format = bgr0\n timeout = 3s\n}\n"), t).unwrap();
        assert_eq!(s.format, Format::Raw { width: 320, height: 240, format: RawFormat::Bgr0 });
        assert_eq!(s.timeout, Duration::from_secs(3));
        assert!(spec(&block("source c {\n run = x\n parse = mjpeg\n}\n"), t).is_err());
        assert!(spec(&block("source c {\n run = x\n stream = true\n parse = raw\n width = 2\n}\n"), t).is_err());
        assert!(!is_video(&block("source c {\n run = x\n}\n")));
    }
}
