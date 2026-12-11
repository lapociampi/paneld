---
title: "Themes"
description: "What a theme is and what it can change, layout included."
date: 2026-10-29
updated: 2026-12-11
tags: [paneld, themes, ui]
series: paneld
order: 5
seo_title: "Themes: restyle a touch panel, layout included"
seo_description: "A paneld theme is a folder that restyles every component: colours, fonts, backgrounds, shadows, motion, even the layout. Switch themes live."
---

The tokens every theme must set are listed in [Schema](schema.md).

## A theme is a folder

```
p.conf              # screen:theme = glass
themes/glass/
  theme.conf        # theme glass { ... }
  fonts/Inter.ttf
  images/bg.png
  icons/...         # <name>.png, used with icons = icons
```

- **Found by name:** every `themes/<name>/theme.conf` next to the config is read and checked at load and on every reload. Any of them can be named (`screen:theme`, the night `theme`, `extends`, `theme[name]:key`) or switched to with `paneld ctl theme`. A `theme <name> { }` in the config wins over a folder of the same name, and a folder wins over a shipped theme. Naming a theme that exists in none of these places is a check error. A broken theme folder that nothing names is only a warning: `paneld check` reports it and still passes, and the theme is left out (ctl cannot switch to it).
- **Shipped:** `light` (the default look) and `dark` can be named without a folder. Without `screen:theme`, the active theme is the config's first `theme`, or `light` if it has none.
- **theme.conf** holds one `theme <name> { }` with the same name as its folder. Anything else in the file is an error at its line. `include` and `$vars` work as in the config.
- **`extends`** finds a theme the same way, in a folder or in the config: `extends = dark` loads `themes/dark/theme.conf` if the config has no `theme dark`.
- **Asset paths** written in `theme.conf` are relative to the theme's folder: font files, `icons`, `background_image` (and `background` when it is a path), and every literal image `src` in its components. A value from an expression (`src = {{ file }}`, a param a page passes) belongs to the caller, so it is relative to the config folder. Paths in the config, its pages and its inline themes are relative to the config folder.
- **Symlinks:** a path cannot contain `..`. Folders along the path may be symlinks (for example a theme, icons or fonts folder kept elsewhere), but once symlinks are resolved the file must still be inside the folder it is named in.
- **Live reload:** saving `theme.conf`, a file it includes or an asset in a theme folder or its subfolders (`fonts/`, `icons/`, `images/`), or adding a theme folder, reloads like saving the config (through inotify, nothing polls). A broken theme is refused like a broken config: the last good one stays, and the error names the theme file and line.

## What a theme sets

| Part | What | Example |
| --- | --- | --- |
| Tokens | Colors, fonts, sizes, spacing, radius, shadows, background image; read as `theme.x` | `accent = #44aaff` |
| Styles | Properties for every node (`*`), per building block and per named class (a node opts in with `class = ...`), applied in that order. What the node sets itself wins over them in the default state; a state style wins while the node is in that state. States, for a block or a class: `:pressed`, `:checked`, `:disabled` (a node with `enabled = false`), `:focused`, `:hover`, and on a button `:running` (its action call runs) and `:failed` (its last run failed, until the action runs again; default look: a border in the theme's `critical`). A state body cannot change `width`, `height`, `grow`, `visible` or `enabled` | `style button:pressed { scale = 0.96 }`, `style .card { radius = 16 }`, `style .card:pressed { background = #333 }` |
| Components | Replacements for the config's or the library's components, including the page shell (header, navigation, where banners appear): this is how a theme changes the layout. Same params as the one replaced (see below) | `component shell { ... }` |
| Motion | How much moves (`motion`), page transitions, tap feedback, animated value changes, alert banner entrance (see Motion below) | `page_transition = fade 200ms` |
| Inheritance | Start from another theme and change a few things | `extends = dark` |

Pages only use components, so the same pages can look and be laid out differently under each theme.

```paneld
theme glass {
    extends    = dark
    background_image = images/bg.png
    accent     = #44aaff
    font       = fonts/Inter.ttf 18
    motion     = full
    page_transition = slide 250ms

    shadow     = 12 #00000080 0 4

    style .card { radius = 16; shadow = shadow; background = #ffffff20 }
    style button:pressed { scale = 0.96; background = {{ theme.accent }} }

    component stat_tile {
        param label: string
        param value: number
        column { class = card; ... }
    }
}

theme dim {
    extends = glass
    accent  = #886622
    motion  = none
}
```

## Backgrounds and shadows

- **Behind every page:** the `background` token (a color, a gradient or an image, [Schema](schema.md) 8.1.1) fills a screen-sized backdrop, and `background_image` goes on top of it, fitted with `cover`. They are separate layers, so a gradient or image `background` shows through a transparent `background_image`. The shipped shell and its body are transparent; its header and navigation bar use `surface`. A theme's own `shell` that paints a background hides both layers.
- **Any node:** `background = linear 135 #1e3c72 #6dd5ed`, `background = images/card.png contain`, in a style too (`style .card { background = ... }`); a path in a theme folder's file is relative to that folder.
- **Shadow:** `shadow = <size> [<color>] [<x> <y>]`. The `shadow` token holds a shadow value that a style can name (`shadow = shadow`). Any other token works the same way (`lifted = 16 #00000080 0 8`, `shadow = lifted`).

### Cost

Measured on x86 (one core, release build) with a page of 12 cards on a 4-column grid, 800x480. The second column is the cost of building the page: the first time it is shown (or after it left the page cache), after a reload or after a theme switch. A value change (a poll, a tap) updates the page in place and redraws only the widgets that show it, such as one card's text, not all 12 cards and the background:

| Page | ms per full redraw | ms per rebuild and redraw |
| --- | --- | --- |
| Color background, no shadow | 1.46 | 1.75 |
| 12 shadows of 4 / 16 / 32 px | 2.34 / 2.36 / 2.44 | 2.50 / 2.56 / 2.69 |
| Vertical gradient background | 1.50 | |
| 135 degree gradient | 1.93 | |
| Radial gradient | 2.43 | 2.71 |
| Full-screen image background | 1.71 | 1.98 |

The Pi 3B+ is about 10 times slower. Shadows are capped at 32 px. LVGL keeps the blurred corner of the last shadow drawn (`LV_DRAW_SW_SHADOW_CACHE_SIZE` 64: shadow plus radius up to 64 px), so cards with the same shadow and radius are blurred once per frame (12 cards with 32 px shadows take 2.78 ms without the cache). A gradient is recomputed on every redraw; a fitted image is decoded only once. A page with a full-screen background image, 8 shadowed cards and values changing every second kept a flat RSS (15.97 to 15.99 MB over 60 s, including 1.7 MB for the fitted image) and used 1.5% of one x86 core (1.2% without the image and shadows).

## Inputs

Toggles, sliders, selects, keypads, buttons and dialogs take their colors from the active theme, unless a style or the node sets them:

| Part | Color |
| --- | --- |
| A toggle that is on, a slider's value and knob, the chosen option, a keypad's OK, a button, a dialog's buttons | `accent`. Text on it is `on_accent` if the theme sets it, otherwise white if that reaches 3:1 contrast (WCAG luminance; `#2196f3` keeps white), otherwise black if that contrasts more (a pale `#5eead4` gets black) |
| A toggle that is off, a slider's track, keys, option rows, a dialog's header, box borders | the `track` token if the theme has one, otherwise a faint `muted` |
| A select's box and the list it opens, a keypad's line and keys' panel, a dialog | `surface`, with `text` |

A button with a solid `background` (on the node or in a style) and no `color` in the same body gets its text color by the same rule, for that background. Styles change these colors like any other property. On a `toggle` `color` is the on color and `track` the off one (`style toggle:checked { color = #00c853 }`), on a `slider` `color` is the value and knob, `track` the rest. On a `select`, a state style applies where that state shows: `:checked` on the chosen option (the button of `buttons`, the middle row of `roller`, the chosen row of the list a `dropdown` opens), and on `buttons` each state on the buttons (`style select:pressed { background = #333 }`). A keypad's styles apply to its line of digits.

## Precedence

| Order (later wins) | Source |
| --- | --- |
| 1 | Built-in defaults |
| 2 | Library components and pages (shipped) |
| 3 | The config's own components and pages, which replace library ones of the same name |
| 4 | The active theme, then the themes it extends (nearest first): tokens, styles and components |
| 5 | A property written directly on a node in a page |

A literal value on a node ignores the theme, so prefer tokens.

## Components

- A theme's `component <name> { }` replaces the config's or the library's `<name>` while the theme, or a theme extending it, is active. The night theme uses its own components; where it has none, the config's and the library's apply again.
- It takes the same params as the one it replaces: names, types, and which are optional (defaults may differ). So a call that passes the check works under every theme. A theme that needs other params must use a new component name.
- A component that only themes define must take the same params in every theme, and every theme that can be active (`screen:theme`, the night theme) must define or inherit it if a page or a config component calls it.
- `paneld check` checks theme components like the config's: body, params, calls inside them.

## Fonts

- **Built in:** Roboto (the default, also `sans`), Open Sans, Noto Sans, Montserrat and Inter, regular and bold, Latin-1, rendered at any size (6 to 200 px) by LVGL's TinyTTF.
- **From the theme:** any `.ttf` file up to 4 MiB, relative to the theme's folder (or the config folder for a theme written in the config), and inside the folder it is named in (see Symlinks above). An edited file is read again when the config reloads. `bold` does not apply to a file; name the bold file instead.
- A font value is `<family> <size> [bold]`: `font = roboto 20`, `font_big = montserrat 32 bold`, `font = fonts/Inter.ttf 18`.
- The theme's `font` is used by everything that does not set one. A node's `font` can also name a token directly: `font = font_big`.
- LVGL's symbol glyphs (icons inside text, the keypad's keys) are not in the TTF files. They come from a bitmap Montserrat of the nearest size, the last fallback of every font. Roboto, Open Sans and Noto Sans have no arrows and take them from Montserrat.

## Motion

- `motion = full | reduced | none`, default `reduced`: fades and value animations, no full-screen slides. The Pi draws in software, so full-screen effects cost CPU.
- Each animation has a lowest level it runs at; below that level the change happens at once.

| Token (default) | What moves | Lowest level |
| --- | --- | --- |
| `page_transition` (`fade 120ms`) | Going to another page (a `goto`, the navigation, `ctl goto`): `fade` brings the new page in over the old one; `slide` moves the old one out to the left and the new one in from the right (from the left going `back` or to an earlier `nav` page). It starts one frame in (33 ms at the default `screen:fps`, at most a quarter of the duration), so the first frame already shows the new page, and lasts the full duration. Taps wait until it ends. A value change on the same page never moves the page | `fade`: `reduced`, `slide`: `full` |
| `value_transition` (`300ms`) | `arc`, `bar` and `chart` values, eased from the value shown ([Schema](schema.md) 8.3) | `reduced` |
| `tap_transition` (`50ms`) | A press: what a `:pressed` style changes (`scale`, `opacity`, colors, border) moves there and back, on buttons and nodes with `on_tap` / `on_hold` | `reduced` |
| `banner_transition` (`fade 200ms`) | The shipped shell's alert banner coming in (its `enter`, [Schema](schema.md) 8.1); any node can have an `enter` | `fade`: `reduced`, `slide`: `full` |

- A transition is `<fade|slide|none> [<duration>]`, a duration `none` or up to `2s`.
- **Idle means asleep:** each animation runs once and ends. After that nothing is redrawn and the loop goes back to sleeping a full second. While the screen is off nothing animates: going to sleep jumps every animation to its end, and on waking the screen shows the current values at once.
- A spinner (`spinner`, a running button) and a `text` with `overflow = scroll` are content, not motion: they move at every level while shown.
- **Cost**, measured on x86 (one core, release build) at 800x480, with a page of 12 cards with a bar each and frames 33 ms apart. A full rebuild and redraw (a value change, no motion) takes 3.5 ms:

| Animation (300 ms, 10 frames) | ms per frame, avg / max |
| --- | --- |
| Page `fade` (both pages drawn, the new one blended) | 4.1 / 5.3 |
| Page `slide` (both pages drawn, moved) | 2.5-3.1 / 3.8 |
| 12 bars moving | 1.4 / 3.1 |

The Pi 3B+ is about 4 to 6 times slower per frame on this kind of drawing (10 times on gradients and shadows, see above), so a fade takes about 16 to 30 ms of a 33 ms frame there. It fits, with little to spare. On x86 the daemon used 0.5% of a core when idle, 10% during a value animation and 13% during a page fade, back to 0.5% as soon as each ended.

**Frame rate:** `screen:fps` (default 30, [Schema](schema.md) 12) spaces the frames of every animation; `motion` decides which animations run at all (spinners and scrolling text always do).

| Device | Setting |
| --- | --- |
| Weakest | `motion = none`: no transitions, value animations or tap feedback (`reduced` drops only slides). This saves the most; spinners and scrolling text still step at `fps` |
| Some animation, less CPU | a lower `fps`, e.g. 15-20: the same animations in fewer, coarser steps |
| Fast (a desktop, a faster board) | `fps = 60` for smoother motion |
| Any, at night | a low `night { fps = ... }`: animations are coarser and tap feedback can lag by up to one frame (`1000 / fps` ms), which matters little when nobody is looking |

## Switching

- One theme is active (`screen:theme`). A night theme takes over in the screen's night hours (`screen { night { theme = dim } }`), with its tokens, styles and components.
- `paneld ctl theme <name>` switches to any theme (the config's, a folder's, `light`, `dark`); `paneld ctl theme` says which is active; `paneld ctl theme --reset` hands control back to the config and the night hours. On the socket: `{"cmd": "theme", "args": {"name": "dark"}}` (without `name` it only reports), `{"cmd": "theme_reset"}`; the result is the active theme's name, also in `status` as `theme`. Like `set` and `goto`, a theme set over ctl is not saved: it lasts until `--reset` or a restart, and survives a reload if the new config still has that theme. While it is set, night hours still dim and idle the screen but do not change the theme.
- Every theme is checked with the config. A ctl switch also checks that the theme has every theme-only component the pages call. A theme or config that fails the check is not applied, and the error is shown.
- paneld ships a `light` and a `dark` theme, defined in `library.conf` like the shell.
