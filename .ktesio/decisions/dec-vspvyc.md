+++
id = "dec-vspvyc"
kind = "decision"
title = "Hekma terminal D8: an open SSE stream keeps an auto-started host alive, capped at 8 h"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:dec-xx78wm"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

An open SSE stream (`/v0/events`) keeps an auto-started Service Host alive, capped at 8 hours. `hekma top` shows the time left on its Host tab. Without it, `hekma events` against an auto-started host dies at the host's idle exit. A host started by an Operator (`hekma serve`) is unaffected. `top` and `events` never start a host themselves; until this lands, `events` uses `find()` and says "no host is running". Applies to PRs 3.2 and 4.3.
