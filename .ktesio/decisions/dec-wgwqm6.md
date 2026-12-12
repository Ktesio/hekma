+++
id = "dec-wgwqm6"
kind = "decision"
title = "Hekma terminal D3: tables drop whole columns; supersedes the ratified 80-column design"
created = "2026-12-12"
links = ["touches:int-enj9yb"]
paths = ["docs/commands.md", "crates/hekma/src/ui.rs"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

Human-readable tables drop whole low-priority columns instead of clipping cells, with uppercase dim headers. `--wide` shows every column. Below a floor width a table becomes a card layout. Piped output stays 80 columns wide. Ids, headers and numbers are never clipped above the card floor, and `est. $` is never lost.

Supersedes the "ratified 80-column design" that docs/commands.md cites (the paragraph on the Metering Source not being a human `list` column, "the compact table is the ratified 80-column design"). That design kept one fixed column set at 80 columns and let cells truncate; it is replaced by priority-drop at the same 80-column pipe width. The PR that changes the Fleet table (2.4a) rewords that paragraph. Applies to PRs 2.4a, 2.4b and 2.5a/b.
