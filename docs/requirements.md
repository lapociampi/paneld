---
title: "Requirements"
description: "What paneld is, what it does and what it deliberately leaves out."
date: 2026-10-29
updated: 2026-12-11
tags: [paneld, requirements]
series: paneld
order: 1
seo_title: "Requirements: what paneld does and leaves out"
seo_description: "The scope of paneld, a native touch panel for small Linux boards: what it must do, what it leaves to the config, and what is out of scope."
---

This page covers v1. The exact keys are in [Schema](schema.md) and the decisions behind them in [Decisions](decisions/index.md). Open points are marked `TBD`.

## 1. Principle

The program is a generic engine: it draws widgets, runs commands and keeps a little state. Everything specific lives in config files:

- which pages and widgets exist and how they look;
- where every value comes from;
- what every button does;
- what counts as an alert.

A "Shut down" button runs the shutdown command written in the config. An alert appears because a command in the config reported it, for example `curl` reading an ntfy stream. Another setup needs other config files, not another binary.

**Boundary test:** if a feature needs the program to know a service name, an API path or a protocol, it belongs in the config. The program's only contact with the outside world is running a command and reading its output.

## 2. UI model

### Why not templates or a fixed widget list

- Text templates (Jinja2 style) produce text, not a UI: two languages, errors only after rendering, logic mixed into markup, and in practice HTML output, which rules out a native UI ([ADR 0003](decisions/0003-ui-model.md)).
- A fixed widget list (`gauge: {...}`) limits customization to the options the author foresaw.

### Building blocks

The UI is a tree of building blocks from a small, fixed set, drawn natively and written in the config format ([Config format](config-format.md), [ADR 0006](decisions/0006-config-format.md)):

- layout: `row`, `column`, `grid`, `stack`, `scroll`, `slot` (where a component puts its children);
- visual: `text`, `icon`, `image`, `rect`, `arc`, `bar`, `line`, `chart`, `qr`, `spinner`;
- input: `button` (shows its action running, done or failed), and `slider`, `toggle`, `select`, `keypad` for values, which take `on_change`. Any node can also take `on_tap` and `on_hold`.

Every property is stylable: size, padding, colors (from the theme), font, radius, border, opacity.

Each building block maps to one LVGL object ([ADR 0002](decisions/0002-rust-lvgl.md)). The drawing code is kept separate from the engine, so another renderer remains possible. There is no escape hatch to raw markup.

### Components

- Named, parameterized pieces of UI built from building blocks or other components, with declared parameters.
- The built-in widgets (gauge, stat tile, button with status, alert card) are components in a library file written in the same language. Users copy and change them, or write their own, without changing the program.
- A new building block (a truly new drawing primitive) is a program change; that is the price of portability and validation.

### Expressions

- `{{ ... }}` only in property values, never as structure, for example `color = {{ temp > 70 ? theme.critical : theme.ok }}`.
- The only control flow in the tree: `repeat <name> in {{ list }} { }` and `visible = {{ }}`.
- The same expression language is used for alert mapping and conditions: CEL ([ADR 0004](decisions/0004-cel.md)).

### Validation

- The whole tree is checked against a schema before anything is drawn; component parameters are checked too.
- Errors report file and line. On an error the program keeps the last good config and shows the error on screen.

### Sketch

See the example in [Config format](config-format.md).

## 3. Themes

Details: [Themes](themes.md) ([ADR 0008](decisions/0008-themes.md)).

- A theme is a folder: tokens (colors, fonts, sizes, spacing, radius, shadows, background image), styles per building block, state and class, replacement components (so it can change the layout), motion, and `extends` for variants.
- Components use the theme's tokens (`theme.critical`), not raw values, so a theme restyles the whole UI.
- Fonts: five built-in families (Roboto, Open Sans, Noto Sans, Montserrat, Inter) and any TTF from the theme, rendered at runtime ([ADR 0015](decisions/0015-fonts.md)).
- Motion: `full | reduced | none`, default `reduced`.
- One theme is active; a night theme takes over in the screen's night hours. Every switch is validated first.
- The program ships a light and a dark theme.

## 4. Commands

Every integration is a command: mostly `curl`, also `ssh`, `wakeonlan`, scripts.

- **Form:** an argv list run directly with no shell, or explicitly a shell string (`sh -c`) when pipes are needed.
- **Inputs:** values from the UI are typed and validated (number range, one of a list, pattern) and reach the command as separate argv items or environment variables, never pasted into a shell string.
- **Result:** exit code 0 is success, anything else a failure with stderr shown. stdout is the value: text, number or JSON. Pick a field with a path; for anything harder, use `jq` inside the command.
- **Limits:** each command has a timeout (default 10 s) and is killed when it runs out. An action runs once at a time; taps while it runs are ignored.
- **Privileges:** commands run as the program's own unprivileged user. Anything privileged goes through sudo rules or ssh forced commands set up outside the program.
- **Environment:** each command gets a clean environment and runs from the config folder. Output size is limited, and only a few commands run at once ([ADR 0013](decisions/0013-command-runner.md)).
- **Secrets:** `secret` items read an environment variable or a file and are never written in the config. They work only inside `run` and `env`, and are masked in logs.

## 5. Sources

Sources are commands. Components and alerts bind to a source and optionally a field of it.

| Kind | Runs | Example |
| --- | --- | --- |
| poll | every N seconds, and when its page opens | a temperature, a speed, a list of VMs |
| stream | long-running, restarted if it exits; each stdout line is one event | `curl -sN <ntfy>/topic/json`, `journalctl -f -o json` |
| on demand | when a button or page asks | a connectivity test, a QR code |
| video | while a page shows it; its output is JPEG or raw frames ([ADR 0026](decisions/0026-video.md)) | `curl -sN <camera>/stream`, `ffmpeg -i rtsp://... -f mjpeg -` |

- Per source the program keeps the last value, its time and whether the last run failed. Stale and failed values are shown as such.
- Polled values keep a short in-memory history for small charts (for example the last hour). Longer history comes from a source that returns a series. There is no database.
- A source can poll always or only while a page using it is on screen (`active`).
- The value is shaped by a `parse` step (text, number, JSON, lines) and a `value` expression; no separate transforms.
- Sources are named items: any page, component or alert can use the same one.
- A failing poll source retries less and less often; a stream that exits restarts with backoff ([ADR 0013](decisions/0013-command-runner.md)).

## 6. Actions

- A button runs an action. Before the command, the action can ask for missing inputs (select, slider, keypad, toggle), the PIN and a confirmation. The button shows running, then done or failed; afterwards the action can set vars, go to a page or refresh the sources the config names.
- Actions take typed parameters, so one action serves every item of a list (`on_tap vm_stop { vm = {{ item.id }} }`).
- Chaining: `then` runs another action on success, `else` on failure.
- Inputs never hold their own value: a toggle or slider shows its `value` expression (a source or a var) and runs `on_change` when touched. No optimistic UI: the display follows the real state after the action.

`TBD`: action menus (several actions per list item).

## 7. Alerts and reminders

- The config maps events from any source to an alert: id, state (firing or resolved), severity (critical, warning, info), title, text, link.
- A poll source can raise an alert from a condition on its value.
- The program keeps the active list and the history, and handles acknowledge (stays listed, no banner) and snooze (1 day, 1 week).
- Severity: critical shows a banner and wakes the screen at night; warning shows a banner; info and reminders show a badge.
- Reminders are scheduled alerts in the config (id, interval, text, link). Marking one done records the date and schedules the next one.
- A link can be shown as a QR code (for example a runbook).
- Alerts have instance ids, so one rule can track many alerts and a repeated event updates the same alert.
- History is kept for a configured time (`alerts { history = 30d }`).
- No sound in v1.
- When a source that feeds alerts is down, it raises its own warning alert, so a silent stream gets noticed ([ADR 0013](decisions/0013-command-runner.md)).

## 8. Screen

- Idle timer, night hours, wake on touch or on a critical alert.
- Screen on, off and brightness are commands in the config (the backlight path differs per screen).
- The first tap on a sleeping screen only wakes it.

## 9. Security

- PIN for the actions the config marks. It comes from a secret and is stored as a hash; once entered, it stays unlocked for a short time.
- Confirmation for actions the config marks.
- Log of every action run: time, action, inputs (secrets masked), result, duration.

## 10. State and config

- Local state: a small file with acks, snoozes, reminder dates and alert history; survives restarts.
- Config: hypr-style files joined by `include` ([Config format](config-format.md)), schema-checked, reloaded on change.

## 11. Control

- `paneld check` validates a config offline; `paneld ctl` drives the running program over a Unix socket: reload, eval an expression, set vars, go to a page, fire or resolve an alert, status ([ADR 0007](decisions/0007-ctl.md)).

## 12. Not in the program

- Built-in integrations or plugins for specific services.
- A GUI editor: the config is text in a repo.
- Users and accounts.
- Metrics storage, and sending notifications to phones (the config can publish with a command).
- Automation rules ("when X, run Y"): only polls, streams and reminders run on their own.
- A remote view (phone, desktop) in v1.

## 13. Runtime and platform

- As light as possible: one native process ([ADR 0001](decisions/0001-single-process.md)), Rust + LVGL ([ADR 0002](decisions/0002-rust-lvgl.md)). Aim: a binary of a few MB, tens of MB of RAM, near zero CPU when idle.
- First target: Raspberry Pi 3B+ (arm64, Raspberry Pi OS Lite, no desktop), 800x480 DSI touchscreen, 1GB RAM shared with other services. The Pi 4 and 5 use the same drivers.
- Builds for arm64, armv7 and x86_64 as static binaries, cross-compiled from a PC.
- Draws directly on the screen (DRM/KMS or framebuffer), touch from the input devices; no X, Wayland or browser.
- Starts at boot as a systemd service and restarts by itself after a crash.
- Runs on a PC for development in an SDL window.
- Packaging: the binary and a systemd unit. A Docker image is deferred ([Open questions](open-questions.md)).
