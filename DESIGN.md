---
name: paneld
description: A fast, tiny touch panel you set up with plain config files, laid out like a photo-led handbook of use cases.
colors:
  tomato: "#c43e1e"
  on-tomato: "#ffffff"
  on-tomato-soft: "#fff1ec"
  herb-ink: "#17301f"
  herb-ink-soft: "#4d5d52"
  herb-hover: "#24472f"
  page: "#ffffff"
  blush: "#fbece6"
  blush-deep: "#f6d9cd"
  rule: "#ead8d0"
  link-day: "#a8341a"
  lit-day: "#f6c9b8"
  night-page: "#0f1f16"
  night-ink: "#edf3ee"
  night-ink-soft: "#b2c3b7"
  night-tomato: "#b0361a"
  night-blush: "#183024"
  night-blush-deep: "#21402f"
  night-rule: "#2a4535"
  link-night: "#ffa58a"
  lit-night: "#5a2a1c"
typography:
  display:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "clamp(3rem, 7.4vw, 6rem)"
    fontWeight: 800
    lineHeight: 0.95
    letterSpacing: "-0.035em"
  doc-title:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "clamp(2.5rem, 6vw, 4.5rem)"
    fontWeight: 750
    lineHeight: 1.05
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "clamp(2.25rem, 5vw, 3.75rem)"
    fontWeight: 750
    lineHeight: 1.05
    letterSpacing: "-0.02em"
  title:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "clamp(1.75rem, 3vw, 2.25rem)"
    fontWeight: 750
    lineHeight: 1.05
    letterSpacing: "-0.02em"
  subtitle:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "1.375rem"
    fontWeight: 750
    lineHeight: 1.05
    letterSpacing: "-0.02em"
  body:
    fontFamily: "'Atkinson Hyperlegible Next Variable', 'Atkinson Hyperlegible Next', system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 400
    lineHeight: 1.6
    fontFeature: "tnum"
  lede:
    fontFamily: "'Atkinson Hyperlegible Next Variable', 'Atkinson Hyperlegible Next', system-ui, sans-serif"
    fontSize: "clamp(1.125rem, 1.7vw, 1.375rem)"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.02em"
  action:
    fontFamily: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 700
    lineHeight: 1
    letterSpacing: "-0.005em"
  mono:
    fontFamily: "'Source Code Pro Variable', 'Source Code Pro', ui-monospace, monospace"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.65
rounded:
  sm: "5px"
  md: "8px"
  lg: "10px"
  pill: "999px"
spacing:
  gutter: "clamp(16px, 4vw, 56px)"
  wide: "1360px"
  measure: "68ch"
  section: "clamp(64px, 9vw, 128px)"
  chapter: "clamp(40px, 7vw, 96px)"
  row: "28px"
components:
  button-primary:
    backgroundColor: "{colors.herb-ink}"
    textColor: "{colors.page}"
    typography: "{typography.action}"
    rounded: "{rounded.pill}"
    padding: "16px 24px"
  button-primary-hover:
    backgroundColor: "{colors.herb-hover}"
  button-line:
    backgroundColor: "transparent"
    textColor: "{colors.herb-ink}"
    typography: "{typography.action}"
    rounded: "{rounded.pill}"
    padding: "16px 24px"
  button-line-hover:
    backgroundColor: "{colors.blush}"
  chapter-band:
    backgroundColor: "{colors.tomato}"
    textColor: "{colors.on-tomato}"
    padding: "clamp(40px, 7vw, 96px) clamp(16px, 4vw, 56px)"
  requirements-card:
    backgroundColor: "{colors.page}"
    textColor: "{colors.herb-ink}"
    rounded: "{rounded.lg}"
    padding: "26px 28px"
  code-panel:
    backgroundColor: "{colors.blush}"
    textColor: "{colors.herb-ink}"
    typography: "{typography.mono}"
    rounded: "{rounded.lg}"
    padding: "18px 20px"
  inline-code:
    backgroundColor: "{colors.blush}"
    rounded: "{rounded.sm}"
    padding: "0.1em 0.35em"
  config block:
    rounded: "{rounded.md}"
    padding: "9px 12px"
  config block-lit:
    backgroundColor: "{colors.lit-day}"
  step-number:
    backgroundColor: "{colors.tomato}"
    textColor: "{colors.on-tomato}"
    rounded: "{rounded.pill}"
    size: "30px"
  pager-link:
    backgroundColor: "{colors.blush}"
    textColor: "{colors.herb-ink}"
    rounded: "{rounded.lg}"
    padding: "18px 20px"
  pager-link-hover:
    backgroundColor: "{colors.blush-deep}"
  scheme-toggle:
    backgroundColor: "{colors.blush}"
    textColor: "{colors.herb-ink}"
    rounded: "{rounded.pill}"
    size: "40px"
---

# Design System: paneld

## Overview

**Creative North Star: "The Use Case Book"**

The site reads like a photo-led handbook. Each use case opens on its render, then lists the config blocks behind it and the setup steps, beside the real config. Tomato-red bands open the landing page and every doc page; the rest is a clean white page in deep herb-green ink, with blush as the quiet tint for code, boxes and the block kinds section. At night it is the same layout on a deep green page, and the red bands stay. The visual inspiration was a modern photo cookbook, but the copy never uses food words: use cases, config blocks, setup, requirements.

Density is generous: wide 1360px frame, big grotesk headings, a 68ch reading column. Character comes from color, photography and a few strong devices (requirements card, config block list, numbered setup, the spec label), not from ornament. Light and dark follow the system setting, with a toggle that remembers the choice.

**Key Characteristics:**
- Tomato chapter bands with white type head every page (landing hero, each doc).
- White (not cream) page, herb-green ink and herb-green action.
- Blush tint for everything boxed: code, inline code, pager, hardware line, block kinds band.
- Full-bleed photo tiles; the photos carry the only soft shadows.
- Bold warm grotesk for headings and actions, a highly legible sans for reading, mono only for config.
- Pill buttons and numbered red discs; 10px corners on panels.

## Colors

Three voices: tomato for chapters and numbering, herb green for ink and action, blush for anything boxed. Every token has a night counterpart; the CSS swaps one set of custom properties (`--page`, `--ink`, `--red`, `--blush`, ...) by `prefers-color-scheme` or `data-theme`.

### Primary
- **Tomato** (light `tomato`, night `night-tomato`): chapter bands, numbered setup and step discs, list markers, the current-page underline in the nav and the current-chapter bar in docs contents, text selection, the caret, the brand mark. Darkened at night so white type keeps contrast (6.2:1).
- **On-Tomato White** (`on-tomato`): all type on a chapter band.
- **On-Tomato Blush** (`on-tomato-soft`): secondary type on a chapter band (lede, dates, fine print).

### Secondary
- **Herb Ink** (`herb-ink`): body text and headings by day, and the solid action button. Hover deepens to **Herb Hover** (`herb-hover`). At night the action inverts to pale ink on the dark page (`night-ink` bg, `night-page` text, hover pure white).
- **Clay Link** (`link-day` / `link-night`): inline links and the focus ring (white on the red bands). Underlined, 1.5px, thickening to 3px on hover.

### Tertiary
- **Blush** (`blush` / `night-blush`): code panels, inline code, blockquotes, table heads, pager links, the hardware line, the scheme toggle, the block kinds band, docs chips on mobile.
- **Blush Deep** (`blush-deep` / `night-blush-deep`): hover state of blush surfaces; scrollbar thumb.
- **Lit** (`lit-day` / `lit-night`): the highlight on a config block and on its lines in the config.

### Neutral
- **Page** (`page` / `night-page`): the ground. Also the requirements card and tile-name pills, so they read as paper set on the band or photo.
- **Herb Ink Soft** (`herb-ink-soft` / `night-ink-soft`): secondary text (captions, credits, intros under section heads, page numbers in contents).
- **Rule** (`rule` / `night-rule`): 1px hairlines: masthead bottom, footer top, block kinds and step row dividers, table rows.
- **Night Ink** (`night-ink`): text on the night page.

### Named Rules
**The Chapter Page Rule.** Tomato is a full-width band that opens a page, never a tint or a card fill. A page has one band, at the top; the rest of the color budget is herb and blush.

**The Herb Action Rule.** The action is always herb green on a red band, in both schemes: the chapter button stays `herb-ink` with white text even when the night action inverts elsewhere.

**The Blush Box Rule.** Anything boxed sits on blush, never on gray and never on a full-black block. On a blush section, nested code panels switch to the page color.

## Typography

**Display Font:** Bricolage Grotesque (variable, with system-ui)
**Body Font:** Atkinson Hyperlegible Next (variable, with system-ui)
**Label/Mono Font:** Source Code Pro (variable), for config and commands only

**Character:** A bold, warm, slightly quirky grotesk sets headings, nav, buttons and numbers at weights 700 to 800; a sans built for legibility carries all reading at 18px. Body numerals are tabular throughout.

### Hierarchy
- **Display** (800, clamp(3rem, 7.4vw, 6rem), 0.95, -0.035em): the landing hero headline only, max 11ch.
- **Doc Title** (750, clamp(2.5rem, 6vw, 4.5rem), 1.05): the doc page headline on its chapter band, max 18ch.
- **Headline** (750, clamp(2.25rem, 5vw, 3.75rem), 1.05): landing section heads. Use case names step down to clamp(2rem, 3.6vw, 3rem).
- **Title** (750, clamp(1.75rem, 3vw, 2.25rem)): prose h2. **Subtitle** (1.375rem) for prose h3, 1.125rem for h4.
- **Body** (400, 1.125rem, 1.6): all reading text; prose column max 68ch. Section intros run 1.1875rem in soft ink.
- **Lede** (400, clamp(1.125rem, 1.7vw, 1.375rem), 1.5): the first paragraph on a chapter band.
- **Label** (700, 0.875rem, 0.02em): the terms inside the requirements card. Sentence case, never uppercase.
- **Action** (700, 1.125rem, 1): buttons and use case links. Nav links are 600 at 1rem.
- **Mono** (400, 0.875rem, 1.65): code panels and command blocks; inline code at 0.88em.

### Named Rules
**The Grotesk Speaks, The Sans Reads Rule.** Bricolage sets anything you scan or press (headings, nav, buttons, step numbers, table heads, label figures); Atkinson sets anything you read. Mono appears only where the text is config or a command.

**The No Uppercase Rule.** Nothing is set in uppercase or tracked caps; labels are sentence case at small size with at most 0.02em tracking.

## Layout

- **Frame:** content max 1360px (`wide`), side gutter clamp(16px, 4vw, 56px). Prose column 68ch.
- **Chapter band:** full-bleed red; inner padding clamp(40px, 7vw, 96px) on the landing, clamp(36px, 5vw, 64px) top on docs.
- **Landing hero:** 7fr / 4fr grid, headline left, requirements card right; one column under 860px.
- **Photo tiles:** three renders edge to edge in a 16:11 row right under the hero. Under 760px they become a horizontal snap scroller at 78vw each, with 8px gaps and rounded corners.
- **Use cases:** 7fr / 5fr (alternating to 5fr / 7fr), photo plus config on the wide side, the use case card on the narrow side, sticky only on screens at least 1000px tall. One column under 960px with the photo first.
- **Rows, not cards:** the block kinds (4fr / 7fr) and install steps (44px disc / 4fr / 7fr) are rows split by 1px rules, 28px vertical padding.
- **Docs:** 240px sticky contents beside the prose; under 900px the contents become a wrap of blush pill chips above the text.
- **Rhythm:** section heads open with clamp(64px, 9vw, 128px) above; use cases are separated by clamp(64px, 8vw, 112px).
- **Masthead:** sticky, 68px, page color at 92% with a blur; wraps the nav to its own row under 640px.

## Elevation & Depth

Mostly flat, with depth layered by color (red band, white page, blush tint). Soft ambient shadows lift only things that sit on top of something: photos, the requirements card on the red band, and label pills on photos.

### Shadow Vocabulary
- **Ambient lift** (`box-shadow: 0 1px 2px rgb(23 48 31 / 0.08), 0 12px 32px -12px rgb(23 48 31 / 0.25)`; night `0 1px 2px rgb(0 0 0 / 0.3), 0 12px 32px -12px rgb(0 0 0 / 0.6)`): photos, on-screen screenshots, tile-name pills.
- **Card on band** (`box-shadow: 0 2px 0 rgb(0 0 0 / 0.08), 0 24px 48px -24px rgb(0 0 0 / 0.45)`): the requirements card on the chapter band only.

### Named Rules
**The Photo Rule.** Shadows belong to photographs and to paper laid on the red band. Panels, code, buttons and pager links stay flat.

## Shapes

- **Panels** (10px): code panels, command blocks, blockquotes, pager links, photos, the requirements card.
- **Small boxes** (8px): config block rows, the hardware line, screenshot frames.
- **Inline code** (5px).
- **Pills** (999px): every button, the scheme toggle, photo tile-name tags, mobile docs chips, numbered discs.
- **Hairlines** (1px rule) divide rows; 2px lines mark state (nav underline, contents bar, use case card subheads in red).
- **The nutrition label** is the one hard-edged object: 3px ink frame, 10px ink bar under its caption, 1px ink rows, square corners.

## Components

### Buttons
Round, warm and solid.
- **Shape:** full pill (999px).
- **Primary:** herb green with white type, grotesk 700 at 1.125rem, 16px 24px, optional 20px leading icon. On the red band it stays herb green in both schemes.
- **Hover / Focus:** deepens and lifts 1px (160ms, cubic-bezier(0.16, 1, 0.3, 1)); press returns to rest. Focus is a 3px link-color outline at 3px offset; on a red band the ring is white.
- **Line:** transparent with a 2px inset ring in the ink color; hover fills blush.

### Chips
- **Docs chips (mobile):** blush pills, 6px 12px; the current chapter is tomato with white type.
- **Photo tile-name pills:** page-color pill over the photo, grotesk 700 1rem, ambient lift.

### Cards / Containers
- **Requirements card:** white paper on the red band, 10px corners, 26px 28px, card-on-band shadow. Terms in the red label style (link color at night), descriptions at 1rem.
- **Use case card:** not a box; a column (sticky on tall screens) with name, intro, a blush hardware line, then subheads underlined 2px tomato.
- **Pager links:** blush, 10px, 18px 20px, small soft-ink caption over the chapter name in grotesk; hover blush deep.

### Inputs / Fields
None on the site.

### Navigation
- **Masthead:** brand (tomato mark, grotesk 800 1.5rem) left, links right in grotesk 600 1rem, scheme toggle at the end (40px blush disc, moon or sun line icon).
- **States:** hover shows a 2px rule underline; the current page a 2px tomato underline.
- **Docs contents:** numbered list on a 2px rule rail; hover fills blush with a blush-deep bar; current is bold with a tomato bar.
- **Footer:** rule on top, soft-ink fine print left, ink links right.

### Config block Lighting (signature)
Config blocks are buttons: a mono name (600, 0.9375rem) over a soft-ink description. Hovering or focusing one fills it with Lit and lights the matching lines in the use case's config panel with the same color plus a 3px tomato bar at their left (200ms ease-out); a tap or click keeps it lit (aria-pressed, the row gets a 2px tomato outline). The description darkens to full ink while lit. Under 960px a tap scrolls the lit lines into view.

### Setup and Steps
Numbered lists drop native markers for tomato discs with white grotesk 800 numerals: 30px in use case setup steps, 44px in install steps.

### Code Panels
Blush panels, 10px corners, 18px 20px, mono 0.875rem/1.65, scrolling sideways. Highlighting uses the site's code themes: herb ink, keys in a mid green, comments soft italic, block kinds bold, and tomato (clay at night) only for live `{{ }}` expressions.

### Nutrition Label
The performance facts set as a label card: caption in grotesk 800 2rem, rows with a grotesk 700 name, soft small note, and a right-aligned grotesk 800 1.5rem figure in tabular numerals.

## Do's and Don'ts

### Do:
- **Do** open every page with one full-width tomato chapter band carrying the page's headline in white.
- **Do** put code, quotes, table heads and pager links on blush with 10px corners.
- **Do** keep the action herb green with white type on the red band, in both schemes.
- **Do** use tomato discs for any numbered sequence (setup, install, steps).
- **Do** lay reference content as rows divided by 1px rules rather than as card grids.
- **Do** define every color for both schemes through the shared custom properties; check secondary text on the band at 4.5:1.
- **Do** keep the photo tiles' rise (900ms, staggered 110ms, reduced-motion safe) as the only entrance motion; hover feedback stays under 200ms except the 700ms photo zoom.

### Don't:
- **Don't** use tomato as a tint, a card fill or a text color for body copy; it is a band, a disc, a marker or a 2px state line.
- **Don't** put code on gray or in a full-black block.
- **Don't** set labels or headings in uppercase or tracked caps, or add small labels above headings.
- **Don't** use food or cooking words in the copy (recipe, ingredients, serves, method); say use cases, config blocks, requirements, setup.
- **Don't** shadow flat UI (buttons, panels, pager links); shadows are for photos and paper on the band.
- **Don't** use mono outside config, commands and code names.
- **Don't** switch to cream or off-white paper; the day page is pure white.
