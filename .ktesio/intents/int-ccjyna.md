+++
id = "int-ccjyna"
kind = "intent"
title = "Story 23.4: Wire hold, release, reroute and reject (FR-56, FR-43, FR-7)"
created = "2026-12-01"
supersedes = ["int-egs19s"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 23: Attach and Wire Control.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Run-level dispositions with precedence (reject / breach `block` > hold > reroute > pass); each verb clears only its own reason. (line 1610)
ac2: Holds queue a Run's new calls in arrival order with a per-Run cap (typed hold-full response plus an Anomaly); hold end causes recorded; held count and oldest age reach `hekma ps`. (line 1612)
ac3: Reroute to routes configured through `hekma binding` (a custodied key never leaves its origin); reject reuses 19.2's typed non-retryable response. (line 1614)
ac4: The FR-7 amendment: a wire hold may stand in for native pause, surfaced as qualified. (line 1616)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1609)
