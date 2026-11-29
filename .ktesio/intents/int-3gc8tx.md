+++
id = "int-3gc8tx"
kind = "intent"
title = "Story 21.9: Bound labels — `hekma label` (FR-49, FR-60, AD-20, AD-25)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: *(Added by the readiness gate, 2026-10-30, ruled by Islam as D3.)* Runs after 21.2 and before 21.3, so Policies have bound labels to select. (line 1517)
ac2: `hekma label` sets and removes bound labels on Runs, with `--selector`, `--dry-run` and `--yes` like every Run verb; `/v0/runs/{id}/labels` mirrors it; Operator bearer only. (line 1519)
ac3: A Caller can never set a bound key; each change is an event and re-resolves the Run's Policies. (line 1521)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1516)
