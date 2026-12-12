+++
id = "dec-mwhx8k"
kind = "decision"
title = "Hekma terminal D4: top confirms anything that ends, parks or breaches a Run; FR-57 is at least as strict as the CLI verb"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:int-rbm9yv", "touches:int-fgbt6e", "touches:int-1jdmrm"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

In `top`, anything that ends, parks or breaches a Run asks first and shows its blast radius ("pauses agent X: 3 Runs"). That covers stop, reject, close, drain, a budget lowered below what has been used (even with action warn, the dialog states the effect for warn, pause and stop), and any verb hitting more than one Run or a whole process. Only `resume`, `release` and label edits act at once, and each leaves an undo line. Keys are never case-paired between a harmless and a destructive action.

FR-57 in the PRD (int-1jdmrm) says the hotkeys each confirm "exactly as the matching CLI verb does", and story 21.7 (int-rbm9yv ac2, int-fgbt6e ac2) "as the CLI verb does". It is recorded here as "at least as strict as the CLI verb": `top` also confirms stop, reject and close on a single Run. The PRD and epics text stay as written; int-rbm9yv is restated with this wording when phase 4 starts (PR 4.0), not before. Applies to PRs 5.2 to 5.5.
