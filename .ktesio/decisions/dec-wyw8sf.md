+++
id = "dec-wyw8sf"
kind = "decision"
title = "Stack CI PR 3 on PR 2's branch"
created = "2026-11-30"
links = ["implements:int-5f74ds"]
tags = ["ci", "unattended"]
subject = "Stack PR 3 on PR 2's branch: both rewrite every step of the test and coverage jobs, so off-main PRs would conflict"
+++

Chosen: stack (recommended), unattended: the brief asked for three PRs off main, but PR 2 adds a gating `if:` to every step of the test and coverage jobs and PR 3 rewrites those same steps, so two off-main PRs would conflict on nearly every line. PR 3 is branched from PR 2 and its PR targets PR 2's branch; GitHub retargets it to main when PR 2 merges and its branch is deleted. Merge order is unchanged (1, 2, 3).
