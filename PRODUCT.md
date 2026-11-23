# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Everybody who wants a touch panel next to their things, not only developers. The primary reader is someone with low technical background who wants to understand how to write paneld config files: what a page, a source, an action, a theme is, and how to change one. Self-hosters and homelab people (comfortable with ssh, curl, systemd) install and wire it up; contributors read the architecture and the ADRs.

## Product Purpose

paneld is a fast, tiny native touch panel set up with plain config files: it draws a touch UI (an 800x480 screen on a Raspberry Pi is the first target) that shows live values and runs commands on tap. The website (GitHub Pages) explains what it is, lets people download it, and teaches the config format so a non-expert can write one. Success: a visitor understands the idea from the front page and can write or edit a working config from the docs.

## Positioning

Not a kiosk wrapping a web page: one static binary (about 3.5 MB), about 5.8 MB of RAM and 0.2% CPU on a Pi 3B+, no browser, no runtime. It knows no service: every integration is a command, so it works with anything reachable from a shell. Everything specific (pages, looks, data sources, buttons, alerts) lives in short, readable hypr-style config files.

## Operating Context

The panel lives on a wall, a desk or a rack, often on a small 5" DSI touchscreen. Configs are edited in a text editor (there is a VS Code grammar in editors/vscode), checked with `paneld check`, reloaded live on save. Releases are on GitHub (aarch64 and x86_64 static archives with SHA256SUMS).

## Capabilities and Constraints

- Site: Astro (bun) in `site/`, rendering the Markdown in `docs/` (YAML front matter, relative .md links, no # heading in bodies). The same Markdown must stay readable on GitHub and publishable on a blog. Deployed to GitHub Pages under a base path (`/paneld`).
- Scope: a landing page plus the docs and ADRs.
- Docs today are design-heavy (requirements, architecture, schema, ADRs); a beginner-facing guide to writing configs is not written yet (open content decision, not invented here).
- Plain ASCII in text: no em/en dashes, fancy arrows or curly quotes.
- JavaScript tooling: bun only; every dependency must earn its place.

## Brand Commitments

- Name: paneld, lower case. Tagline in the README: "A fast, tiny touch panel you set up with plain config files."
- Voice: short, plain, factual; tables and lists over prose; no hype.
- License name: Kuroi. Repo: github.com/lapociampi/paneld.

## Evidence on Hand

- Real screenshots made with `paneld shot`: `docs/images/hero.png` and per-example pages (homelab, smart home, system monitor), 800x480.
- Measured numbers in README.md "Light by design" (Pi 3B+) and ADR 0025 (frame rate).
- Real config examples in `examples/` (homelab, smart-home, system) and the config snippet in README.md.
- Five shipped themes, a released v0.1.0. No testimonials, users, stars or press: none may be invented.

## Product Principles

- Plain files over hidden state: everything you see comes from a config you can read.
- Light by design: measured numbers, never adjectives.
- Never a blank screen: errors are shown with file, line and column.
- Agnostic: the program knows no service; commands do the integration.
- Approachable: a non-expert should be able to read a config and guess what it does.

## Accessibility & Inclusion

Readers include non-technical people: plain language, explain terms on first use, readable code samples, WCAG AA contrast, works on phones.
