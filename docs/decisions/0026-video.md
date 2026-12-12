---
title: "ADR 0026: Video from a command's frames"
description: "How paneld shows a live camera or any other video: a command writes JPEG or raw frames to stdout, paneld decodes them with libjpeg-turbo and draws them in a video block."
date: 2026-12-11
tags: [paneld, adr, video, sources]
series: paneld
order: 33
---

- Status: Accepted. Adds `parse = mjpeg | raw` and its keys to sources and the `video` block ([Schema](../schema.md) 4.1 and 8.3).
- Date: 2026-12-11

## Context

- A panel that shows the live feed of an IP camera (a doorbell, a garage, a 3D printer) is a common wish. The only picture was the `image` block: PNG files, decoded once and cached by path.
- Cameras and video servers speak many things: MJPEG over HTTP (`multipart/x-mixed-replace`), single JPEG snapshots, RTSP with H.264 or H.265, HLS, WebRTC. paneld must not learn any of them ([ADR 0005](0005-commands-only.md)): a protocol in the code is a service in the code.
- What they have in common, once a command has fetched them: a byte stream of JPEG pictures, or something a converter (ffmpeg, GStreamer) turns into JPEG or raw pixels.
- The Pi 3B+ draws in software ([ADR 0025](0025-frame-rate.md)) and decodes in software unless a converter uses its hardware decoder.

## Decision

The command fetches and converts; paneld splits frames off its stdout, decodes and draws them. No protocol in the code, two frame formats.

| Point | Rule |
| --- | --- |
| Source | A source with `parse = mjpeg` or `parse = raw`, and `stream = true` (one long-running command, restarted with backoff) or `poll` (a snapshot command run every interval). It keeps the other source rules: `env`, secrets, `cwd`, `paneld check`; a camera on another host is reached with `run = ssh ...` (a `remote_kind` member cannot be a video source). `value` and `history` are refused; its value is `{width, height}` |
| `mjpeg` | JPEG pictures one after another; any bytes between them are skipped. Covers multipart HTTP as `curl -sN` prints it, `ffmpeg -f mjpeg -`, `gst ... jpegenc ! fdsink`, and a snapshot poll |
| Splitting | A picture starts at `FF D8 FF`; its marker segments are walked by their lengths (an EXIF thumbnail does not end it) and each scan is read to the next marker that is not a restart; it ends at `FF D9` after a scan. Over 4 MiB, or a bad marker: dropped, and the next start looked for after it. Linear in the input, whatever it holds |
| `raw` | Frames of `width` x `height` pixels in `format` (ffmpeg's `-pix_fmt` names: `rgb565le`, `rgb24`, `bgr24`, `rgba`, `bgra`, `rgb0`, `bgr0`, `gray`), at most the image limit. For streams a converter decodes (RTSP on the Pi's hardware decoder), where encoding to JPEG again would cost more |
| Decode | libjpeg-turbo's libjpeg API, through a small C layer that keeps its `longjmp` errors out of Rust, into XRGB8888. Its DCT scaling picks the smallest of 1/8, 1/4, 1/2 and 1 that needs no upscaling for the block (the other eighths have no fast inverse DCT and decode slower than full size on the Pi). Refused, the frame dropped: a picture over 16 Mi pixels (4096x4096) before scaling, 12-bit, lossless and arithmetic-coded pictures, a progressive one with more than 64 scans or needing more than 32 MiB (a 4K 4:2:0 one decodes, a 4K 4:4:4 one does not), and a cut one (libjpeg would show the rest gray). A picture over the image limit (2x the screen's pixels, at most 1 Mi) at the scale chosen decodes at a smaller one |
| Fit | The decoder thread fits the picture to the block (`contain`, `cover`, `fill`, `none`; the exact area average down, a separable filter with fixed taps and no division per pixel; nearest pixel up), so LVGL draws it 1:1. Blocks of other sizes or fits drawn in the last second from one source share one decode, large enough to cover the largest, and LVGL scales each; a block not drawn for a second (on a page kept off screen) has no say, or the page on screen would be scaled by LVGL on every frame (15 ms a frame at 776x348 on the Pi) |
| Threads | Per source: a worker (runs the command, watches it), a reader (splits frames into the source's slot, the newest replacing an untaken one), and a decoder. The decoder takes a frame once the UI has drawn the last one it published, so it keeps pace with the screen; while nothing draws them (no block, or one hidden, scrolled away, `visible = false`), one a second, for `ok` and the size. `fps` caps it further. The same bytes for the same block are not decoded again. The UI thread only points an image at the newest frame ([ADR 0010](0010-threads.md)) |
| Health | `ok` has one owner: true once a picture decoded; false with no error while hidden and until the first picture after (connecting); false with the reason when the command cannot start or exits (with its last stderr line), sends nothing for `timeout` (stopped and started again), or sends three pictures in a row that do not decode |
| Lifecycle | `active = visible` is required: the command runs only while a page that shows the source is on screen and the screen is awake; hidden, it is stopped, its buffers are freed and its blocks drop their last picture. A `video` block, a `source` param passed to a component with one, or (for a computed name) any video source counts as shown. An alert or action reading it does not keep it running; `refresh` and alert `from` naming it are check errors. A command that ignores SIGTERM is killed after 2s |
| Block | `video { source = <name or expr>; fit = ... }`: an LVGL image, filling its parent unless sized. It shows the newest picture at once when built (a page built again does not flash empty), its own background before the first and once the source is hidden (a restarting stream keeps its last picture). `--verify` treats it as restless, like a spinner |
| Build | libjpeg-turbo as a git submodule at `vendor/libjpeg-turbo`, pinned to a release tag (3.2.1), compiled by `lvgl-sys/build.rs` with `cc` like libdrm ([ADR 0017](0017-vendored-libdrm.md)): the 8-bit decompressor's sources only (the 12- and 16-bit init functions it links to are stubs that refuse), its generated headers written by `build.rs`, no CMake, `NO_GETENV`. aarch64 gets the Neon SIMD (C intrinsics; zig cc or GCC 12+); x86_64 builds without SIMD (it needs `nasm`), fast enough on a PC. Always built. The C layer is `csrc/paneld_jpeg.c`; the safe wrapper is `paneld_ui::jpeg`, in the crate that already holds the `unsafe` |

## Consequences

- One code path for every camera: paneld supports two byte formats, and a new protocol costs a config line, not a release.
- A page with a running video is never idle: it decodes and draws at the camera's rate, up to the screen's. Off screen or asleep it costs nothing; a camera that resends its last frame costs nothing either.
- The static aarch64 binary grows by 227,504 bytes (3,522,496 to 3,750,000; building the 12- and 16-bit decoders as stubs saved another 105 KB). Configs without video pay nothing at run time.
- RAM per shown source: the newest undecoded frame (at most 4 MiB, typically tens of KB), the decoded picture and two or three fitted ones (XRGB8888; 400x240: 384 KB each), freed when the source is hidden.
- No audio, no seeking, no H.264 in the binary: those stay in the converter command.
- The same decoder could later let `image` take JPEG files; not part of this decision.

Measured on the Pi 3B+ (static aarch64 build, `paneld shot` drawing into memory at the default `fps = 30`, about 25 frames a second under `shot`'s 20 ms steps), a camera simulated by a shell loop sending JPEGs (ffmpeg `testsrc2`, `-q:v 5`) at 15 a second, `fit = cover`. CPU is user + sys of the paneld process over 20 s after 10 s of warm-up, as % of one core.

| Case | CPU | RSS |
| --- | --- | --- |
| No video (a text page) | 0.4% | 5.0 MB |
| 640x480 resent once a second, unchanged | 0.4% | 6.9 MB |
| 640x480 into 400x240 | 26% | 7.3 MB |
| 640x480 into 800x480 (full screen) | 41% | 9.5 MB |
| 1280x720 into 400x240 | 27% | 7.1 MB |
| 1280x720 into 800x480 | 45% | 9.4 MB |

On the panel itself (DRM, the screen on), a Logitech C920 webcam through mjpeg-streamer (640x480 at 15 fps, about 25 KB a frame, `--mode full-on-demand`), `PANELD_PERF` on; CPU of the paneld process as % of one core, and the decoder thread's share:

| Page | CPU | Decoder | Decode + fit a frame | Drawing a frame |
| --- | --- | --- | --- | --- |
| No video | 0.1% | - | - | - |
| `contain`, 464x348 shown | 31% | 23% | 5.0 + 6.8 ms | 4.5 ms |
| `cover`, 776x348 (grows: nearest pixel) | 24% | 15% | 5.5 + 3.4 ms | 5.0 ms |
| `cover`, a 400x240 tile | 24% | 19% | 6.5 + 5.8 ms | 2.1 ms |

A faster source (two of its frames sent in turn by a shell loop): at about 25 a second, 35 to 45%; at 42 a second, 30 drawn (the screen's `fps`), 37 to 54%. Leaving the page stops the command (`curl` here), and the server closes the camera. The per-frame times above are 1.2 to 1.6x those of a warm loop (below) on the same frame: cold caches and the `ondemand` governor.

Decode alone (XRGB8888, per picture): 640x480 at full size 4.1 ms, at 1/2 2.3 ms; 1280x720 at full size 11.1 ms, at 1/2 6.5 ms, at 1/4 5.1 ms. Entropy decoding, which does not scale, is most of a small decode: a lower `fps` or a camera's smaller substream saves more than a smaller scale. The rest of the cost is fitting and drawing.

## Alternatives considered

| Option | Why not |
| --- | --- |
| An HTTP / RTSP client in paneld | A protocol in the code ([ADR 0005](0005-commands-only.md)); every new camera kind would need a release; a network stack in a light binary |
| Parse the multipart headers (`Content-Length`) | Ties paneld to HTTP framing; marker splitting also takes ffmpeg's and GStreamer's output, which has no headers |
| TJPGD (LVGL's built-in JPEG decoder) | Tiny, but several times slower than libjpeg-turbo with Neon; on the Pi the decode is a large part of a frame's cost |
| LVGL's `LV_USE_LIBJPEG_TURBO` image decoder | Goes through LVGL's image cache and file decoder on the UI thread; no scaling to the block, no frame dropping |
| The TurboJPEG API | Its library also carries the compressor, transforms and image file loaders; the libjpeg API alone has the decoder, scaling and the output formats needed |
| ffmpeg or GStreamer linked in | Megabytes of codecs; the converter command already gives every codec, and the Pi's hardware decoder, for free |
| A file rewritten per frame plus an `image` reload | A write, a read and a PNG encode and decode per frame; no frame dropping; flicker from half-written files |
| Decode every frame that arrives | A camera faster than the screen would spend the Pi's CPU on pictures nobody sees; the draw gate decodes only what is drawn |
