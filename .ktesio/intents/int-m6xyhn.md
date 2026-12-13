+++
id = "int-m6xyhn"
kind = "intent"
title = "Draw every CLI colour from one palette of roles, with the site shades behind HEKMA_THEME=brand"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-6km772"]
paths = ["crates/hekma/src/ui/palette.rs", "crates/hekma/src/ui.rs", "crates/hekma/src/ui/color.rs", "docs/output.md"]
tags = ["cli-visual", "hekma-terminal", "status-done"]
+++

Plan PR 1.3 of the terminal goal (int-enj9yb, phase 1: colour only, no text change), under D1 (dec-fvdj5v): the terminal's 16 ANSI colours are the default and the brand shades are opt-in. Before, `crates/hekma/src/ui.rs` called `.green()`, `.yellow()`, `.red()`, `.cyan()` and `color256(81)` directly, and clap's styles named `AnsiColor`s of their own, so there was no single place a role's shade was decided and no way to choose the site's shades.

Acceptance checks:
ac1: Given `ui::palette`, then it defines the roles Ok, Warn, Bad, Handle, Quiet and Text and one `paint(role, text, stream)` entry point (with `paint_bold` for a line's subject), and no direct colour call is left in `crates/hekma` outside it; `status_label` and clap's `Styles` draw from it.
ac2: Given no `HEKMA_THEME` (or `ansi`, or empty), then the roles are green, yellow, red, cyan and dim, the terminal's own 16 colours; `COLORTERM` alone changes nothing.
ac3: Given `HEKMA_THEME=brand`, then the roles take the site shades `#39ff88`, `#ffb000`, `#ff4d5e`, `#3ee6ff`: truecolour when `COLORTERM` is `truecolor` or `24bit`, else the 256-colour indexes 84, 214, 203, 81, which a test pins as the nearest xterm-256 colours to those hexes.
ac4: Given any other `HEKMA_THEME` value, then one `• note:` on stderr names it and the default palette is used.
ac5: Given table column headers, then they are dim (not bold, not cyan) with their text unchanged; the `▸` title marker and the `•` info marker are dim.
ac6: Given colour off for a stream (PR 1.2's per-stream decision), then no theme adds an escape: piped output and `--json` stdout are byte-identical under every theme, and exit codes are unchanged.
ac7: Given the tests, then they pass a `Palette` and a forced `console::Style` and never toggle colour or the palette process-wide.
ac8: Given `docs/output.md`, then it lists the palette, the six roles, `HEKMA_THEME` and `COLORTERM`.
