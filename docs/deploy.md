---
title: "Deploy"
description: "Cross-compile paneld for an arm64 Linux board and run it as a systemd service."
date: 2026-10-30
updated: 2026-12-12
tags: [paneld, deploy, pi, systemd]
series: paneld
order: 7
seo_title: "Install paneld on a Raspberry Pi with systemd"
seo_description: "Cross-compile paneld for a Raspberry Pi (arm64), install it as a systemd service, set a PIN, reach other hosts over ssh and diagnose problems."
---

The first target is a Raspberry Pi 3B+ (arm64) on Raspberry Pi OS Lite ([Requirements](requirements.md)). The same build runs on any Linux board with `/dev/dri/card*` (DRM/KMS) or `/dev/fb0` (fbdev) and a touchscreen on `/dev/input/event*`.

## Build toolchain

paneld is cross-compiled on a Linux machine with [`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild). It links `musl` libc statically, so the binary runs on any Linux kernel, whatever libc the board has.

`zig cc` compiles the C parts (LVGL, libdrm). The link uses `rust-lld` (shipped with rustup) and Rust's own musl, whose allocator is musl's mallocng. `.cargo/musl-static.toml` sets this up and is passed with `--config`. Without it, zig links its own libc, whose malloc (`heap.SmpAllocator`) never returns memory, so paneld's RSS grows with every command it runs.

```
rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
pacman -S zig              # or: brew install zig; apt install zig
cargo install cargo-zigbuild
```

## Feature flags

The `lvgl-sys` and `paneld-ui` crates have a Cargo feature per LVGL display backend:

| Feature  | Backend                      | Pulls in     |
| ---      | ---                          | ---          |
| `sdl`    | SDL2 window on a PC          | `libSDL2`    |
| `drm`    | DRM/KMS on a Linux device    | `libdrm`     |
| `device` | DRM/KMS (preset)             | `libdrm`     |
| default  | `sdl`                        | `libSDL2`    |

Every build also includes the fbdev and evdev drivers. They need no external library, and fbdev is the fallback when nothing else works.

## Cross-compile for the Pi

```
# From the workspace root. Produces a stripped, about 2.7 MB static binary.
cargo zigbuild --config .cargo/musl-static.toml \
    --target aarch64-unknown-linux-musl \
    -p paneld --no-default-features --features device --release
```

`scripts/build-static.sh [--check] [target] [-- cargo args]` runs the same command. The target defaults to `aarch64-unknown-linux-musl`; `x86_64-unknown-linux-musl` gives the desktop static build (about 3.2 MB, static-pie). Cargo args after `--` replace `--features device`. Sizes are as of commit `9f129b2` and grow with later features. Always keep `--config .cargo/musl-static.toml`.

`--features device` adds the DRM/KMS backend; without it the binary has fbdev only. DRM needs libdrm, from one of two places:

- **Vendored** (default; static, nothing to install on the Pi): `vendor/libdrm` is a submodule at `libdrm-2.4.134`, fetched by `git submodule update --init --recursive`. `lvgl-sys` compiles libdrm's core into the binary (about 80 KB). Set `PANELD_LIBDRM_SRC` to use another checkout.
- **System**: a cross-sysroot with libdrm's headers and library (e.g. a Pi root tarball under `--sysroot`). The default zig toolchain has neither.

libjpeg-turbo's decoder (for `video` blocks) is always built from `vendor/libjpeg-turbo`, a submodule at `3.2.1`, with Neon on arm64 (about 220 KB of the binary). It needs `zig cc` or GCC 12 or later.

The binary ends up at `target/aarch64-unknown-linux-musl/release/paneld`.

### Allocator check

`scripts/check-musl-malloc.sh <binary>...` fails unless `malloc`, `free`, `calloc` and `realloc` resolve to musl's mallocng: each defined once, `malloc` as musl's weak alias, `free` and `realloc` going to `__libc_free` and `__libc_realloc`. A strong override, such as Zig's libc malloc (`heap.SmpAllocator`), fails it. It needs `nm` and `llvm-objdump`, and an unstripped build (`CARGO_PROFILE_RELEASE_STRIP=none`), since it reads symbols.

`scripts/build-static.sh --check [target]` does both: it builds with symbols, copies that binary to `paneld.unstripped` next to the release one, checks it, then builds the stripped binary. Run it before every deploy.

```
scripts/build-static.sh --check aarch64-unknown-linux-musl
scripts/build-static.sh --check x86_64-unknown-linux-musl
```

## Releases

Each GitHub release has static binaries, so you don't need a toolchain on the board:

| Archive | For |
| --- | --- |
| `paneld-vX.Y.Z-aarch64-linux-musl.tar.gz` | Raspberry Pi 3, 4 and 5 on a 64-bit OS, other arm64 boards |
| `paneld-vX.Y.Z-x86_64-linux-musl.tar.gz` | PCs, mini PCs |
| `SHA256SUMS` | Checksums of both |

`uname -m` on the board tells you which archive to take: `aarch64` or `x86_64`. There is no release build for a 32-bit OS (`armv7l`).

An archive holds the binary, `paneld.service`, `INSTALL.md` (a short version of the steps below), `LICENSE`, and in `licenses/` the licenses of everything built into the binary.

```
# Next to the downloaded archive and SHA256SUMS:
sha256sum -c SHA256SUMS --ignore-missing
tar -xzf paneld-vX.Y.Z-aarch64-linux-musl.tar.gz
cd paneld-vX.Y.Z-aarch64-linux-musl
```

Then follow [Install on the device](#install-on-the-device) with the unpacked `paneld` and `paneld.service` instead of the built ones, or follow `INSTALL.md`.

To make a release, run `.github/workflows/release.yml` once: Actions, `release`, Run workflow, or `gh workflow run release.yml -f bump=patch`. `bump` is `patch`, `minor` or `major`; `draft` and `prerelease` are optional. With `draft`, the tag is created when you publish the draft on the releases page. The workflow runs from `main` and:

1. Bumps `version` in `Cargo.toml` (0.1.0 becomes 0.1.1, 0.2.0 or 1.0.0), updates `Cargo.lock` to match, and pushes both as one commit, `release vX.Y.Z`, to `main`. It stops if tag `vX.Y.Z` already exists, and pushes nothing if `main` moved in the meantime.
2. Runs `.github/workflows/release-executor.yml` on that commit. It checks that the version is `X.Y.Z` (or `X.Y.Z-pre`), matches `Cargo.toml` and has no tag yet; runs the tests, clippy and `paneld check` on the examples; builds both targets with `scripts/build-static.sh --check` (the allocator check above); packs them with `scripts/package-release.sh`; then tags the commit `vX.Y.Z` and creates the release, with notes from the commit messages since the last tag. Nothing is published unless every step passes.

`release` refuses to bump a version that was never released: the first release, or a bump whose executor run failed. Release that version by running `release executor` by hand: `gh workflow run release-executor.yml -f version=X.Y.Z`, with the version already in `Cargo.toml` on `main` (`-f sha=...` picks a commit). After a failed run, fix the cause and use "Re-run failed jobs" on it: that releases the bump commit it already pushed. "Re-run all jobs" or a new `release` run would bump again. Run one release at a time.

The bump is pushed with the workflow's own token. A protected `main` refuses it unless a ruleset lets GitHub Actions bypass the protection, or the push uses a deploy key.

`scripts/package-release.sh VERSION TARGET [OUT_DIR]` packs a local build the same way, into `dist/` by default. Run it after `scripts/build-static.sh --check TARGET`; it needs `jq` and GNU tar.

A run that fails during upload can leave a draft release behind. Delete it on the releases page before you run again.

## Install on the device

```
# Copy the binary and the systemd unit.
scp target/aarch64-unknown-linux-musl/release/paneld pi@panel:/tmp/paneld
scp packaging/paneld.service pi@panel:/tmp/paneld.service

# On the device:
sudo install -m 0755 /tmp/paneld /usr/local/bin/paneld
sudo install -m 0644 /tmp/paneld.service /etc/systemd/system/paneld.service
sudo useradd --system --no-create-home --shell /usr/sbin/nologin --groups video,input paneld
sudo install -d -m 0750 -o paneld -g paneld /etc/paneld /var/lib/paneld
sudo cp paneld.conf /etc/paneld/paneld.conf

sudo -u paneld paneld check -c /etc/paneld/paneld.conf
sudo systemctl daemon-reload
sudo systemctl enable --now paneld
```

## Text console

Raspberry Pi OS Lite shows a login prompt (`getty@tty1`) and the kernel console on the screen. While paneld runs it owns the display and neither is visible; when paneld exits, the kernel shows the console again. A panel without a keyboard has no use for it, so on the device:

- Disable the login prompt with `sudo systemctl disable --now getty@tty1` and log in over SSH. `systemctl start getty@tty1` brings it back for a local session.
- Add `vt.global_cursor_default=0 logo.nologo quiet` to the kernel command line (`/boot/firmware/cmdline.txt` on the Pi, a single line). This hides the blinking cursor and the boot logo, and cuts most boot messages.

While paneld restarts after a crash (`Restart=on-failure`, 5s), the screen is black or shows the last kernel messages. paneld's unit leaves the console alone: this is device setup, not part of the program.

## Display config

The `display` block is optional. Without it, paneld uses DRM on the card with a connected screen (fbdev if there is none) and the first touchscreen, and logs both at start ([Schema](schema.md), section 13):

```
paneld: display: drm on /dev/dri/card0 (picked)
paneld: touch: /dev/input/event0 (found: 10-0038 generic ft5x06 (79))
```

Set only what detection gets wrong, or rotate the picture:

```paneld
display {
    backend  = drm
    device   = /dev/dri/card1
    touch    = /dev/input/event0
    rotation = 180
}
```

Device paths vary: `card0` on the Pi 3B+ (one GPU device), `card1` on the Pi 4 and 5, where `card0` is the 3D-only V3D. `ls /sys/class/drm/` shows which card has the connector (e.g. `card0-DSI-1`). The touch controller is under `/dev/input/`; `cat /proc/bus/input/devices` or `evtest` lists the devices.

## PIN for guarded actions

Actions with `pin = true` ask for a PIN first ([Schema](schema.md), section 14). The config never holds the PIN, only a secret with its argon2 hash:

```
# On the device. The PIN is read from stdin, so it stays out of
# shell history and `ps`.
read -rs PIN && printf '%s\n' "$PIN" | paneld hash-pin \
    | sudo tee /etc/paneld/pin.hash >/dev/null
unset PIN
sudo chown paneld:paneld /etc/paneld/pin.hash
sudo chmod 0600 /etc/paneld/pin.hash
```

```paneld
secret pin_hash { file = /etc/paneld/pin.hash }

security {
    pin        = pin_hash
    unlock_for = 1m     # one PIN unlocks every guarded action this long
    attempts   = 5      # wrong PINs in a row before a lockout
    lockout    = 5m
}
```

Without a usable `security.pin`, guarded actions refuse to run. A config reload keeps an active lockout, and keeps the unlock window unless the PIN changed.

## Remotes over ssh

A `remote_kind` with `via = ssh` ([Schema](schema.md), section 17) runs `ssh` as the service user, which has no home folder. Give it its own key and a `known_hosts` file it can write:

```
# On the panel: a key only paneld can read.
sudo -u paneld ssh-keygen -t ed25519 -N '' -C paneld -f /var/lib/paneld/id_ed25519

# Trust each host once (or set `host_key = accept_new` in the kind).
ssh-keyscan -t ed25519 10.0.0.5 | sudo -u paneld tee -a /var/lib/paneld/known_hosts >/dev/null

# On each remote: allow the key, ideally for a user that can only do
# what the panel needs (sudo rules for `systemctl reboot`, ...).
cat /var/lib/paneld/id_ed25519.pub   # append to ~/.ssh/authorized_keys there
```

```paneld
remote_kind linux {
    param host: string
    via  = ssh
    host = {{ host }}
    user = panel
    key  = /var/lib/paneld/id_ed25519
    ...
}
```

`known_hosts` defaults to the folder of `app:state` (`/var/lib/paneld`). Commands to the same host share one connection, kept open for a minute after the last one (`reuse`); its socket is in `/run/paneld`. `via = http` needs `curl` (preinstalled on Raspberry Pi OS); `via = socket` needs `sudo apt install socat`.

## Diagnostics

- `journalctl -u paneld -f`: daemon logs.
- `paneld check -c /etc/paneld/paneld.conf`: checks a config offline ([Config format](config-format.md)).
- `paneld shot -c paneld.conf -o page.png [--page P] [--size 800x480] [--rotation 90] [--tap X,Y | --hold X,Y | --down X,Y | --up | --wait MS | --set VAR=VALUE | --source NAME=VALUE | --goto PAGE]...`: renders the UI to a PNG without a display. Steps run first, in order: taps, long presses, a finger put down (or moved, for a drag) and lifted with the steps in between done while it is down, pauses, var sets, page changes (`--goto`, as `paneld ctl goto`) and source results (`--source cpu=42`: a new result with that `value`, as a poll gives; `--source vms=@demo/vms.json`: the JSON in that file, relative to the current directory; a file that cannot be read or is not JSON is an error). With `--rotation`, `--size`, the PNG and the tap points are all in the panel's orientation, as on the device. Sources and tapped actions run for real (`--no-sources`: no source command runs; `--no-actions`: a tapped action runs nothing and ends at once as done); screen commands (`dim`, `power`) do not run, and the alert state file is not opened. `--verify` checks the picture after each step: the screen as drawn (redrawn only where the page asked) against a full redraw, then against the same page built from scratch, pixel for pixel once motion has ended (spinners and scrolling text left out; a colour channel may be 1 apart, as LVGL's shadow cache can draw a short box's shadow 1 step off), and exits 3 if they differ (`PANELD_VERIFY_DIR=<dir>`: the pictures are written there); `--fuzz N [--seed S]` then makes N random changes (source values and failed runs, lists growing, shrinking, reordered and with keys changed, vars, alerts fired, resolved, acknowledged and snoozed, call states, the clock; `--fuzz-taps`: random taps too, and changes landing while a finger is down; `--fuzz-pages`: going to other pages and back, switching the theme and reloading now and then, so changes land on pages kept off screen).
- `PANELD_PERF=1` in the daemon's environment prints timings to stderr, e.g. in a manual run with the service stopped: `sudo -u paneld env PANELD_PERF=1 PANELD_SOCK=/tmp/x.sock paneld -c ...`. It is read once at start; without it nothing is timed. On DRM, one line per drawn frame, `perf t= gap= pre= render= post= wait= total= px=`, times in microseconds unless noted:

  | Field | Meaning |
  | --- | --- |
  | `t` | Frame start, `CLOCK_MONOTONIC` |
  | `gap` | Milliseconds since the last frame started; about one refresh period while something animates (33 at the default 30 fps, 100 at `screen:fps = 10`) |
  | `pre` | Layout and LVGL's buffer sync before drawing; large on the first frame of a new page |
  | `render` | Drawing, plus the flush: the wait for the last page flip and the copy of the changed areas into the panel buffer |
  | `post` | After drawing, until the frame ends |
  | `wait` | LVGL's own flush waits; about 0 on DRM, since the flip wait is inside `render` |
  | `total` | Whole frame; well under the refresh period (33000 at 30 fps) for a smooth animation |
  | `px` | Pixels redrawn (384000 is all of 800x480) |

  And one line per page rebuild, `perf build page=<page> same=<true: a value change, false: navigation> us=<time to build it> ctx= clear= render= [parse= eval= clone= props= font=] tr= at=`: building the context, clearing the old page, rendering the new one (inside it, as `us/count`: parsing `{{ }}` bodies, evaluating them, copying a component call's own properties onto its root (component params and `repeat` items open a scope over the context, nothing is copied), applying node and style properties (includes their evaluation), setting fonts), starting the transition; `at` is the end, on the frame lines' clock. One `perf event at=` line per UI event (a tap) taken from the queue.

  Each `video` source adds one line every 5 s while its frames come, `perf video name= in= taken= same= decoded= decode_ms= fit_ms= size=`: frames a second received, taken by the decoder (the rest dropped: the screen draws slower), skipped as the same bytes as the last, and decoded; the mean decode and fit times; and the picture's size, decoded and as shown (`640x480->464x348`). On the Pi a 640x480 camera frame decodes in about 5 ms and is fitted in 3 to 7.

  A value change updates the page in place instead: one line per update, `perf update page= us= ctx= walk= [...] visited= reapplied= redrawn= restructured= held= made= changes= at=`: the context, the walk over the page's nodes (the same fine slots), the nodes looked at, set up again and restyled, the subtrees built again and `repeat`s whose items changed (built in place: the rest of the page kept), whether something under a finger waits for the release (done then), objects made (0: every object kept), and what changed (`sources.cpu.value`, `vars.mode`, `alerts.count`, `now:minute`, `ago`, `call:<action>`). When an update cannot be done in place, `perf rebuild page= why= changes=` says why (`no such page`, `no page drawn`, `another page`, or a table that does not match the page: a bug, which verify reports) and a `perf build` line follows. Going back to a page kept in the cache (`app:page_cache`) updates it instead of building it: `perf cached page= us= ctx= clear= update= [...] Done { visited, reapplied, redrawn, restructured, held } tr= at=` (`Nothing`: nothing it reads changed); `perf rebuild page= why= cached=true` when it could not be (it is built then). `PANELD_UPDATES=0` builds the page on every change, as before, to compare the two. `PANELD_VERIFY_UPDATES=1` (on in every test) builds each updated page afresh on a scratch screen and compares the two object trees; a difference is logged with the node's place and the process exits 3.
- Memory: on DRM, LVGL draws into a one-frame shadow buffer (1.5 MB at 800x480) that is copied into the panel's buffers. It counts toward RSS.
- `paneld ctl status` / `check` / `reload` / `eval '<cel>'` / `set vars.x=1` / `goto <page>` / `alert fire|resolve|ack|snooze <id>` / `reminder done <name>`: talk to a running daemon over its Unix socket at `$PANELD_SOCK` (set to `/run/paneld/paneld.sock` by the service file; mode 0660; without it `$XDG_RUNTIME_DIR/paneld.sock`, else `/tmp/paneld-<uid>/paneld.sock` in a directory only that user can open). `status` also has `renders` (full page builds since start), `alert_ctx_builds` and `alert_ctx_patches` (the alert and reminder check keeps one context: whole builds of it since start, at start, on a reload or a theme switch, as runs start and end when a rule reads `running`, and each pass when one reads `age`; and patches of what changed into it, one for each pass that follows a change of a source's value or a var, none while nothing changes), `updates` (updates in place), `nodes` (LVGL objects on the screen and its top layer), `node_records` and `node_objects` (the page's node table: records, and the objects they made), `objects_made` (objects pages made since start), `cached_pages`, `cache_bytes` and `cache_hits` (pages kept off screen, their estimated bytes, and pages shown from the cache since start; `nodes` counts their objects too), `rss_kb` (resident memory), and `fps`, `refresh_ms` and `anim_ms` (the frame rate in force, `screen:fps` or the night's, and the periods of the display's refresh timer and of the animation timer). A second daemon refuses to start on a socket that a running one answers on. `--json` prints the raw replies; scripts can also speak the JSON lines directly, e.g. with `socat`.
