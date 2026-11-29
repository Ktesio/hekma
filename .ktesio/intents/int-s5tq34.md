+++
id = "int-s5tq34"
kind = "intent"
title = "Story 20.2: Agents in CI — the GitHub Actions recipe (FR-47)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 20: Adoptability.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: A docs recipe page: a budget-capped agent lane (Token Budget + Cost Cap, Breach Action configured) driving a review-style task under `hekma`, on the static musl artifact (x86_64 runners pinned). (line 1356)
ac2: Wall-clock bounded (`timeout-minutes`); a lane that ends on a bound says which one — budget or clock — in the job output. (line 1359)
ac3: Usage into `$GITHUB_STEP_SUMMARY`, rendered from `--json`: tokens and derived dollars, labeled estimated (FR-22/FR-23). (line 1361)
ac4: Exit-code honesty (FR-26): success, breach and agent failure are distinguishable; no path masks a breach as success. (line 1363)
ac5: Secret plumbing is first-class in the recipe (auth-gated handshakes refuse at `-32000` when logged out — the recipe must show `secret:` wiring, not footnote it). (line 1365)
ac6: Dogfood proof: a Ktesio bot lane runs in this repository's own CI under the recipe — the lane is the recipe's test. (line 1367)
ac7: The composite marketplace Action is deferred (trigger: a third-party user asks). (line 1369)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1355)
