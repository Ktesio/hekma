+++
id = "les-2qtgef"
kind = "lesson"
title = "A story built but waiting over a few days is merged down and re-gated or landed; benchmark fixes land first"
created = "2026-12-01"
paths = ["_bmad-output/implementation-artifacts/**", "crates/hekma-engine/src/store/**"]
tags = ["stacked-prs", "merge-order"]
source = "_bmad-output/implementation-artifacts/epic-24-retro-2026-12-01.md"
+++

What went wrong: 15 stories built 2026-11-13/14 waited about two weeks in a stack. Four PRs gathered 33 merge commits, a fold replayed with 10 text conflicts, schema numbers moved, and the O(n^2) snapshot reload that 24-4's ladder found on 11-14 was found and fixed again by 21-8 on 11-30 (two indexes on one column).
Do instead: after about 3 idle days, merge main into the branch and re-run its gates (record the new base in the spec change log), or fold and land bottom-up at once. A fix a benchmark uncovers ships as its own small PR, first, not inside the story stack.
Example: 24-4's reload fix (#445) vs 21-8's edc5bff0; ledger AI-79.
