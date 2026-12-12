+++
id = "dec-fvdj5v"
kind = "decision"
title = "Hekma terminal D1: 16 ANSI colours by default, brand shades opt-in (HEKMA_THEME=brand)"
created = "2026-12-12"
links = ["touches:int-enj9yb"]
paths = ["crates/hekma/src/ui.rs"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

The terminal's own 16 ANSI colours are the default palette. The brand shades (the site's greens and ambers) are opt-in through `HEKMA_THEME=brand`, using truecolour when `COLORTERM` advertises it and 256 colours otherwise.

Why: the site's neon green and amber fail contrast on light terminals, and macOS Terminal's default profile is light; 16-colour roles follow whatever theme the Operator already chose. Colour means state and nothing else: green running, amber paused, held or past 80%, red failed, over a limit or an anomaly, cyan for what can be typed, dim for structure; every state also has a mark with an ASCII twin.

Supersedes: the engineer's first recommendation (brand shades by default, `HEKMA_THEME=ansi` for light terminals), which the plan's first part reversed. Applies to PRs 1.3 and 2.2.
