---
title: "paneld"
description: "A generic touch panel that draws widgets and runs commands, with everything specific in config files."
date: 2026-10-29
tags: [paneld]
series: paneld
order: 0
updated: 2026-12-11
seo_title: "Docs overview: build a touch panel from config files"
seo_description: "Start here: what paneld is, how a touch panel config is built from sources, actions, pages and alerts, and where each part is documented."
---

paneld is a generic touch panel, "Grafana for actions". The program draws widgets, runs commands and keeps a little state. Everything else lives in config files: the pages and their look, where each value comes from, what each button does, what counts as an alert. It has no built-in integrations: every integration is a command, usually `curl`.

Status: v0.1. The daemon runs on desktop (SDL) and on a Raspberry Pi (DRM/KMS), and every block, key and function in [Schema](schema.md) is implemented. The repo's `README.md` has the examples and build steps.

## Design in short

- **One native process, written in Rust, drawing with LVGL.** No browser and no desktop: it draws directly to the screen and reads touch from the input devices. On a PC it opens in an SDL window for development.
- **Small:** one static binary of about 3.5 MB that uses about 6 MB of RAM on a Pi 3B+, built for arm64 and x86_64.
- **UI as a tree of building blocks** (layouts, text, arcs, charts, buttons...), with reusable components defined in the config and CEL expressions inside property values.
- **Config in a hypr-style format** (`key = value`, blocks, `$vars`, includes), reloaded on save. `paneld check` validates it and `paneld ctl` drives the running program.
- **Commands are the only integration.** Sources and actions are commands. Alerts, reminders and screen sleep are generic features set up in the config.

## Pages

| Page | Contents |
| --- | --- |
| [Requirements](requirements.md) | Scope, boundaries and requirements |
| [Architecture](architecture.md) | How the program is put together |
| [Config format](config-format.md) | The config file syntax |
| [Schema](schema.md) | Everything that can be written in the config |
| [Themes](themes.md) | What a theme can change |
| [Open questions](open-questions.md) | Decisions still to make |
| [Decisions](decisions/index.md) | Design decisions (ADRs) |

## First target

A touchscreen on a home server rack: Raspberry Pi 3B+ (arm64, 1GB RAM shared with other services), Waveshare 5" DSI touchscreen, 800x480, Raspberry Pi OS Lite with no desktop.
