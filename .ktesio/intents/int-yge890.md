+++
id = "int-yge890"
kind = "intent"
title = "23.4: Wire hold, release, reroute and reject (FR-56, FR-43, FR-7)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 23.4: Wire hold, release, reroute and reject (FR-56...#b0886764"
+++

Run-level dispositions with precedence (reject / breach block > hold > reroute > pass); each verb clears only its own reason. Holds queue a Run's new calls in arrival order with a per-Run cap (typed hold-full response plus an Anomaly); hold end causes recorded; held count and oldest age reach hekma ps. Reroute to routes configured through hekma binding (a custodied key never leaves its origin); reject reuses 19.2's typed non-retryable response. The FR-7 amendment: a wire hold may stand in for native pause, surfaced as qualified.

Part of: Epic 23: Attach and Wire Control

Acceptance checks:
ac1: Run-level dispositions with precedence (reject / breach block > hold > reroute > pass); each verb clears only its own reason. (line 1610)
ac2: Holds queue a Run's new calls in arrival order with a per-Run cap (typed hold-full response plus an Anomaly); hold end causes recorded; held count and oldest age reach hekma ps. (line 1612)
ac3: Reroute to routes configured through hekma binding (a custodied key never leaves its origin); reject reuses 19.2's typed non-retryable response. (line 1614)
ac4: The FR-7 amendment: a wire hold may stand in for native pause, surfaced as qualified. (line 1616)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1609)
