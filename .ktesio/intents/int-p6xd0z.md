+++
id = "int-p6xd0z"
kind = "intent"
title = "Story 21.6: Selectors on every verb and `hekma budget` (FR-50)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `--selector`, `--dry-run`, `--yes` on every lifecycle, hold and budget verb; the CLI shows the matched set and confirms; the Control API returns the set with a token and acts on exactly that set, reporting success or failure per Run. (line 1494)
ac2: `hekma budget` reads, sets and raises Token Budgets and Cost Caps on matched Runs; raising re-arms the latch (the 19.3 re-arm, landed here), extending the Governance Vectors additively with a `vectors_version` bump. Raising a ceiling also clears the matching `block` fence reasons on the live Run (19.2's deferred live un-fence). (line 1497)
ac3: Only Operator or Host credentials raise a ceiling. (line 1501)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1493)
