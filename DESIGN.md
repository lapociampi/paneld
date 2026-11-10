---
name: paneld
description: A fast, tiny touch panel you set up with plain config files, specified like an invention on a patent sheet.
colors:
  act: "#1747c7"
  act-ink: "#ffffff"
  paper: "#ffffff"
  paper-2: "#f3f3f3"
  ink: "#141414"
  muted: "#5f5f5a"
  line: "#141414"
  rule: "#d8d8d3"
  mark: "#e8eefc"
  blueprint: "#14386c"
  blueprint-raised: "#1a4380"
  blueprint-ink: "#e6ecff"
  blueprint-muted: "#b0c0e4"
  blueprint-line: "#dfe7ff"
  blueprint-rule: "#3f5f99"
  blueprint-act: "#ffffff"
  blueprint-mark: "#1d4a8a"
  blueprint-expr: "#ffd98a"
typography:
  display:
    fontFamily: "'Archivo Variable', 'Archivo', 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(36px, 3.9vw, 54px)"
    fontWeight: 700
    lineHeight: 1.04
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "'Archivo Variable', 'Archivo', 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(34px, 4.6vw, 50px)"
    fontWeight: 700
    lineHeight: 1.06
    letterSpacing: "-0.02em"
  section:
    fontFamily: "'Archivo Variable', 'Archivo', 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(26px, 2.6vw, 34px)"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "-0.015em"
  title:
    fontFamily: "'Archivo Variable', 'Archivo', 'Helvetica Neue', Arial, sans-serif"
    fontSize: "21px"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "'Source Serif 4 Variable', 'Source Serif 4', Georgia, 'Times New Roman', serif"
    fontSize: "18px"
    fontWeight: 400
    lineHeight: 1.6
    fontFeature: "font-optical-sizing: auto"
  lede:
    fontFamily: "'Source Serif 4 Variable', 'Source Serif 4', Georgia, 'Times New Roman', serif"
    fontSize: "21px"
    fontWeight: 400
    lineHeight: 1.45
  numeral:
    fontFamily: "'Source Serif 4 Variable', 'Source Serif 4', Georgia, 'Times New Roman', serif"
    fontSize: "18px"
    fontWeight: 400
    lineHeight: 1.6
  figure-label:
    fontFamily: "'Source Serif 4 Variable', 'Source Serif 4', Georgia, 'Times New Roman', serif"
    fontSize: "1em"
    fontWeight: 600
    letterSpacing: "0.02em"
  label:
    fontFamily: "'Archivo Variable', 'Archivo', 'Helvetica Neue', Arial, sans-serif"
    fontSize: "17px"
    fontWeight: 600
    lineHeight: 1.2
  running-head:
    fontFamily: "'Archivo Variable', 'Archivo', 'Helvetica Neue', Arial, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    letterSpacing: "0.04em"
  code:
    fontFamily: "'Source Code Pro Variable', 'Source Code Pro', ui-monospace, Menlo, Consolas, monospace"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.6
rounded:
  none: "0px"
spacing:
  gutter: "clamp(16px, 4vw, 48px)"
  container: "1280px"
  measure: "68ch"
  index: "232px"
  paragraph: "18px"
  row: "11px"
  section-top: "40px"
  frame-offset: "6px"
components:
  button-primary:
    backgroundColor: "{colors.act}"
    textColor: "{colors.act-ink}"
    typography: "{typography.label}"
    rounded: "{rounded.none}"
    padding: "13px 22px"
  button-primary-hover:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.act}"
  button-line:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.none}"
    padding: "13px 22px"
  button-line-hover:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
  tab:
    textColor: "{colors.muted}"
    typography: "{typography.label}"
    padding: "8px 0 10px"
  tab-selected:
    textColor: "{colors.ink}"
  legend-entry:
    textColor: "{colors.ink}"
    padding: "11px 0"
  legend-entry-active:
    backgroundColor: "{colors.mark}"
    textColor: "{colors.ink}"
  index-link:
    textColor: "{colors.muted}"
    padding: "5px 0"
  index-link-current:
    textColor: "{colors.ink}"
  inline-code:
    backgroundColor: "{colors.paper-2}"
    textColor: "{colors.ink}"
    typography: "{typography.code}"
    rounded: "{rounded.none}"
    padding: "1px 5px"
  code-block:
    textColor: "{colors.ink}"
    typography: "{typography.code}"
    rounded: "{rounded.none}"
    padding: "16px 0"
  running-head:
    textColor: "{colors.muted}"
    typography: "{typography.running-head}"
    padding: "0 0 8px"
---

# Design System: paneld

## Overview

**Creative North Star: "The Patent Sheet"**

paneld is presented the way an invention is filed: the real screen is drawn as a figure, numbered leader lines point to its parts, and each number is explained by the config block that makes it. The site is a printed sheet, not a web app. Black ink on white paper with 1px hairlines in light; pale lines on a cyanotype blueprint ground in dark, following the system setting. One blue does the acting. Nothing floats, nothing is rounded, nothing is filled to look like a card.

Density is that of a technical document read at a desk: a firm grotesk for headings and interface, a book serif for reading, italic serif for reference numerals and FIG. labels, mono for config and commands. Sections sit on hairlines in two columns, a heading column and a body column, like the margins of a specification. The only motion is the leader lines drawing in once on load; everything else is state.

The world is deliberately not playful (a magnet-board direction was rejected for that) and refuses the stock dev-tool hero of a centred headline, an install command and a row of feature cards.

**Key Characteristics:**
- White paper and black ink, or blueprint navy and pale lines; one action colour.
- Hairline frames and rules carry all structure; no shadows, no radii, no card fills.
- Reference numerals (10, 20, 100, 110 ...) and FIG. labels in italic serif tie prose to figures.
- Real product screenshots only, framed with an offset hairline like a drawing plate.
- Leader lines draw in once; hover and focus outline parts in the action colour.

## Colors

A two-sheet palette: monochrome ink on paper, or its blueprint negative, with exactly one action colour per sheet.

### Primary
- **Patent Blue** (act): links, the solid button, the current index numeral, selected thumbnails, focus rings, text selection, and the outline plus leader of an active FIG. 1 part. In paper themed code it also marks live CEL expressions, the parts of a config that change.
- **Blueprint White** (blueprint-act): the same role on the blueprint sheet. The action becomes the brightest line on the drawing; text on a blueprint-white button is blueprint navy (act-ink in dark).

### Neutral
- **Paper** (paper): the page ground in light.
- **Paper Tint** (paper-2): inline code only. Never a block or panel background.
- **Ink** (ink): text and headings. **Line** (line) carries the same value for figure frames, leader lines, section rules, table heads and code-block rules.
- **Graphite** (muted): secondary text, captions, ledes, claim numbers, unselected tabs, the running head (6.4:1 on paper).
- **Quiet Rule** (rule): the lighter hairline between rows inside a framed group (legend, listing, steps, spec rows, tabs base line). Decorative only; never the sole boundary of something interactive.
- **Highlight Wash** (mark): the transient ground under an active legend entry.
- **Blueprint** (blueprint): the dark page ground, a cyanotype navy, also the browser theme colour and the code theme ground.
- **Blueprint Raised** (blueprint-raised): inline code on the blueprint sheet.
- **Blueprint Ink / Line / Muted / Rule / Mark**: the dark counterparts of ink, line, muted, rule and mark (ink 9.8:1, muted 6.4:1 on blueprint).
- **Expression Amber** (blueprint-expr): CEL expressions inside code on the blueprint sheet only, because the action white cannot be told from blueprint ink there (8.6:1).

### Named Rules
**The One Action Rule.** Each sheet has one action colour: Patent Blue on paper, white on blueprint. It means "you can act here" or "this is the part being pointed at". No second accent exists outside syntax.

**The Two Sheets Rule.** Light and dark are the same drawing printed twice, switched only by prefers-color-scheme through the same custom properties. Every new token needs both values.

**The Syntax-Only Amber Rule.** Expression Amber lives inside highlighted code on blueprint and nowhere else: not on links, buttons, borders or text.

## Typography

**Display Font:** Archivo (with Helvetica Neue, Arial)
**Body Font:** Source Serif 4 (with Georgia, Times New Roman), optical sizing on
**Label/Mono Font:** Source Code Pro (with ui-monospace, Menlo, Consolas)

All three are self-hosted variable fonts (@fontsource-variable); no web font request leaves the site.

**Character:** A firm, slightly condensed grotesk states things and runs the interface; a calm book serif explains them; the serif's italic is the draughtsman's hand that numbers parts and labels figures.

### Hierarchy
- **Display** (700, clamp 36-54px, 1.04, -0.025em): the landing headline beside FIG. 1 only.
- **Headline** (700, clamp 34-50px, 1.06, -0.02em): one per docs sheet, the page title.
- **Section** (700, clamp 26-34px, 1.1, -0.015em): landing section heads in the heading column. Docs prose h2 is 27px / 1.2.
- **Title** (600, 20-21px, 1.3): prose h3, install step heads. Prose h4 is 18px / 600.
- **Body** (Source Serif 4, 400, 18px, 1.6): all reading text; docs sheets cap at 68ch. Landing body runs 17-19px (claims 19px, notes 17px).
- **Lede** (Source Serif 4, 21px, 1.45, muted): the description under a docs headline, max 40em.
- **Numeral** (Source Serif 4 italic, 18px; 15-21px fluid on FIG. 1): reference numerals, claim and step numbers, index numbers.
- **Figure label** (Source Serif 4 italic 600, inherits size, 0.02em): "FIG. 1", "FIG. 2", "FIG. 3A". FIG. 1's label is 26px / 500 on its own line above the caption.
- **Label** (Archivo 500-600, 15-17px): buttons, nav, tabs, table heads, pager, strong lead-ins in notes. No uppercase text anywhere.
- **Running head** (Archivo 13px, 0.04em, muted, tabular figures).
- **Code** (Source Code Pro, 14-14.5px, 1.6; commands 13.5px).

### Named Rules
**The Italic Numeral Rule.** Every reference number, claim number, step number and FIG. label is set in italic serif. Numbers that point at something are never set in the grotesk.

**The Sans States, Serif Explains Rule.** Headings and interface in Archivo; anything you read as sentences in Source Serif 4. A bold lead-in inside serif prose switches to Archivo 600.

## Layout

- **Sheet:** content max 1280px, side gutters clamp(16px, 4vw, 48px). Masthead and footer hairlines span the text column only, not the gutters.
- **Bands:** each landing section is a two-column band on a top hairline: a heading column (1fr) and a body column (2.6fr), gap clamp(24-64px), 40px above, clamp(56-96px) below. Below 900px it stacks.
- **Hero:** FIG. 1 takes the left 1.75fr; headline, paragraph, button and the legend stack in the right 1fr. Below 1100px the copy goes first, the figure follows, and the legend runs in two columns; below 900px one.
- **Docs:** a 232px index on the left (sticky, its own scroll) and the sheet on the right at 68ch, gap 56px. Below 900px the index collapses into a closed "All pages" disclosure above the sheet.
- **Rhythm:** paragraphs 18px apart; list rows 11px vertical padding with a quiet rule between; docs h2 52px above. Figures sit with their hairline frame offset 6px from the image.
- **Breakpoints:** 1100px (hero restacks), 900px (bands and FIG. 2 collapse; the masthead's sheet list moves to its own row and scrolls sideways), 600px (the running head keeps only the sheet count).

## Elevation & Depth

Flat. There are no shadows and no layers: depth is replaced by line weight. A 1px Line hairline frames or bounds a group; a 1px Quiet Rule separates rows inside it; a 2px stroke in the action colour marks the current or active thing (selected tab underline, active FIG. part outline, selected thumbnail frame, focus ring).

### Named Rules
**The Line Weight Rule.** Hierarchy of containment is said with stroke weight and tone only: rule (quiet), line (frame), 2px action (current). Never with a shadow, blur or raised surface.

## Shapes

Every corner is square (0px). Frames are open drawings, not boxes: code blocks are held between a top and bottom hairline with no side edges and no fill; commands hang from a single left hairline; screenshots get a 1px outline offset 6px, like a plate on a sheet. FIG. 1's leader lines are gentle cubic curves from the part to a numeral in the right margin, the one curved form in the system.

## Components

### Buttons
Two kinds, both rectangular and bold.
- **Shape:** square corners (0px), 1px border.
- **Primary:** solid action colour with act-ink text, Archivo 600 17px, 13px x 22px, optional 18px inline SVG icon at 10px gap. Used for the one decisive action (Download).
- **Hover / Focus:** primary empties to a transparent ground with action text and border (160ms, expo-out ease). Focus is the global 2px action outline at 3px offset.
- **Line:** transparent with ink text and a Line border; on hover it inverts to ink ground and paper text. For secondary actions (Release page in the install steps).
- **Text action:** a plain link in Archivo 600 beside a button ("Learn the config").

### Tabs
- **Style:** Archivo 500 17px, muted, no box, sitting on a Quiet Rule base line, 28px apart; each may lead with its italic FIG. label.
- **State:** hover to ink; selected is ink with a 2px ink underline. Arrow keys move between tabs.

### Code
- **Blocks:** no fill, 1px Line rules above and below, 16px vertical padding, horizontal scroll. Syntax is ink-only: block kinds bold, names italic, keys and values plain, comments italic muted, punctuation muted; only CEL expressions take a colour (Patent Blue on paper, Expression Amber on blueprint).
- **Commands:** mono 13.5px hanging from a 1px left Line, 14px indent.
- **Inline:** paper-2 tint, 1px x 5px, 0.84em, square.

### Navigation
- **Masthead:** brand (Archivo 700 19px), then the docs pages as numbered sheets (an italic serif number, then the title: 1 Overview ... 7 Deploy), GitHub pushed right. It is the only navigation; there is no sidebar. A square 32px hairline button at the end switches light and dark (a moon or a sun, the scheme a press goes to); the choice is kept in localStorage, and without one the system setting decides. Ink links without underline; underline on hover; the current page gets a 2px underline at 6px offset and its number in the action colour. One Line hairline under it.
- **Pager:** previous / next titles in Archivo 600 18px over a top Line, "Previous" / "Next" in italic serif muted; hover to the action colour.

### Running Head
Above every docs sheet, on a Quiet Rule: "paneld docs / <title>" left and "Sheet N of M" right, counted in the masthead's order. Below 600px only the sheet count stays. The sheet is one wide centred column (1040px): tables span it, code and paragraphs fill it.

### Figure Plate with Leader Lines (signature)
The real screenshot in a 920:480 plate: the 800px screen on the left with its offset hairline frame, a right margin carrying italic numerals. Leader curves (1.4px Line) draw in once on load (900ms, staggered 120ms) via stroke-dashoffset, and are simply present under reduced motion. The screenshot is grayscale until the figure is hovered or a part is active, and always in colour on devices without hover. Hovering or focusing a legend entry, numeral or part outlines that part (2.5px action stroke), thickens its leader to 2.6px in the action colour and turns its numeral blue.

### Legend
A list under a Line top with Quiet Rule rows: an italic numeral column (2.6em) and the config block name in mono 600 14px followed by a plain sentence. Hover or focus lays the Highlight Wash under the row and turns the numeral the action colour.

### Listing (numbered config)
FIG. 2: config blocks between Line rules, each with an italic numeral in a 3.4em column, the explanatory note first and its code under it, rows split by Quiet Rules. On narrow screens the numeral moves inline into the note.

### Thumbnails
Four in one row under the large figure, each a 3px-padded button with a Quiet Rule frame; hover to an ink frame; selected is a 2px action frame.

## Do's and Don'ts

### Do:
- **Do** set every reference numeral, claim number, step number and FIG. label in italic Source Serif 4.
- **Do** frame groups with a 1px Line hairline and split their rows with 1px Quiet Rules.
- **Do** keep code blocks unfilled between top and bottom hairlines, highlighted with the paper / blueprint themes.
- **Do** give every new colour token a paper value and a blueprint value on the same custom property.
- **Do** use only real screenshots made by paneld itself (`paneld shot`), framed with a 1px outline offset 6px.
- **Do** mark the current or active thing with a 2px stroke in the action colour.
- **Do** keep motion to the one-time leader draw and short state transitions (160ms, cubic-bezier(0.16, 1, 0.3, 1)), all off under reduced motion.

### Don't:
- **Don't** use box shadows, blurs or raised surfaces for depth.
- **Don't** round corners anywhere (0px).
- **Don't** put fills behind code blocks or wrap content in filled cards.
- **Don't** introduce a second accent; Expression Amber stays inside blueprint syntax.
- **Don't** build a centred dev-tool hero with an install command and a feature card row.
- **Don't** use illustrations, stock imagery or generated rasters; the product draws its own figures.
- **Don't** put playful devices (tilts, stickers, bouncy motion) on the sheet.
