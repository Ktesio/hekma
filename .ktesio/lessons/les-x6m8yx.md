+++
id = "les-x6m8yx"
kind = "lesson"
title = "A PR body's 'do not merge before' or 'review not run' line is a gate: meet or waive it before merging"
created = "2026-12-01"
paths = ["_bmad-output/implementation-artifacts/**"]
tags = ["review", "ai-55", "merge-gate"]
source = "_bmad-output/implementation-artifacts/epic-22-retro-2026-12-01.md"
+++

What went wrong: #405, #407-#409 and #446 merged with bodies still saying "the independent adversarial review hasn't run yet" and "do not merge before your rulings". No spec, tracker or PR records whether the review ran or the rulings arrived, so the record cannot say what was decided.
Do instead: before merging, re-read the PR body and spec change log. Add one dated change-log line per gate ("ruled: ..." or "waived: ..., by ...") and rewrite the PR's status banner. If the gate is not met, do not merge.
Example: spec-23-4 ends "Not done: independent review"; ledger AI-81, AI-82, AI-84.
