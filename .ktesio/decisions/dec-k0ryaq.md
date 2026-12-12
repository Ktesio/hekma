+++
id = "dec-k0ryaq"
kind = "decision"
title = "Hekma terminal D11: the ps footer stays on stderr; the title carries the counts"
created = "2026-12-12"
links = ["touches:int-enj9yb"]
paths = ["crates/hekma/src/cli/ps.rs"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

The `hekma ps` footer stays on stderr. The title line carries the counts too (for example "Fleet  3 agents · 1 running · 2 registered"), so a piped or captured stdout still tells how many. Applies to PRs 2.4a and 2.4b.
