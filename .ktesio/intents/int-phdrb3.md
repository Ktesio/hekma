+++
id = "int-phdrb3"
kind = "intent"
title = "6 retro remediation — actionable action items"
created = "2026-11-29"
tags = ["bmad", "type-chore", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-epic-6-retro-remediation.md#754f9d85"
+++

Problem: The epic-6 retrospective (2026-09-04) recorded 9 action items; 7 are mechanically actionable now and their findings are already triple-sourced (they came FROM adversarial review). The two highest-severity ones leave the frozen v1 contract unguarded (#160) and its gate bypassable (#161).

Acceptance checks:
ac1: Given the merged PR, when a public ktesio-adapter-api item is removed/renamed without announcement, then CI fails (verified by the guard's own negative test or mechanism documentation).
ac2: Given a registered manifest edited to a different major, when the fallback start path runs, then it fails naming both versions + the rule.
ac3: Given grep -rn "PolyForm\|tokens only\|own\[s\] their memory entirely" style stale-pattern checks from the retro findings, then the named stale texts are gone and check_docs.py passes.
ac4: Given the full workspace battery (fmt, clippy, tests, tarpaulin ≥95%, check_docs, test_automation), then everything passes.
ac5: Given the PR merge, then issues #160-#163, #165-#167 auto-close and #164/#168 remain open.

Status: in-review
Full text: _bmad-output/implementation-artifacts/spec-epic-6-retro-remediation.md
