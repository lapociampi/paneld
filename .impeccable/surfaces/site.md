---
version: 1
slug: "site"
primary_target: "site"
related_targets: []
---

Scope: the paneld GitHub Pages site in site/. Landing page (Persuade) at the root; docs and ADRs (Read) inherit the world in their frame.
Audience: everybody, including non-technical readers who want to understand and write config files. Action: download the release, or start learning the config.
User steers: not playful (the magnet board was rejected as too playful), more character than a stock docs site, light and dark following the system setting.
Unresolved: a beginner's guide to writing configs is not written yet (content, not invented here).

## Direction contract

THESIS: paneld specified like an invention: the real screen shown as a patent figure, with numbered leader lines to its parts, and each number explained by the config block that makes it. It refuses the dev-tool hero (centred headline, install command, feature card row) and anything playful.

OWN-WORLD: Patent sheet. Light: white paper, black ink, 1px hairlines, a single blue for actions and links. Dark: blueprint navy ground with pale blue-white lines. Reference numerals and FIG. captions in italic serif; headings in a firm grotesk; reading text in a book serif; config in mono. No shadows, no rounded cards: hairline frames only.

STORY: The visitor sees the real screen as FIG. 1, learns that every part of it is a few lines of config, sees the examples and the measured specification, then downloads it or opens the docs. Order: figure, claims, description of a config, examples, specification, install.

FIRST VIEWPORT: Masthead with a hairline under it. Left two thirds: FIG. 1, the homelab screen in a hairline frame with leader lines to numerals 10, 20, 30. Right third: the headline, one paragraph, the blue Download v0.1.0 button, then the legend mapping 10, 20, 30 to the config blocks behind them.

FORM: Patent Drawing, candidate 1 of my ordered list (round 3, chosen as the pick). seed:c39c2a3ac563e654. Signature interaction: hovering or focusing a numeral or its legend entry draws its leader line in blue and outlines that part of the screen. Docs carry a running head with the page title and "Sheet N of M" from the docs order. Motion: leader lines draw in once on load (stroke-dashoffset), nothing else moves.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
