+++
id = "int-pfb4qz"
kind = "intent"
title = "Deferred: A record_transition failure AFTER the → starting store transaction commits leaves the state com..."
created = "2026-12-08"
supersedes = ["int-f86wwc"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A record_transition failure AFTER the →... 20ac3885#fb80a4f2"
+++

source_spec: spec-15-6-memory-atomicity.md (review round 1, 2026-10-17) summary: A record_transition failure AFTER the → starting store transaction commits leaves the state committed with its transition EVENT unrecorded (no instance.log append, no bus publish, no attributed capture line) — the start then aborts with EngineError::Log while the row says starting (reconciled to failed only by a later adoption/reaper pass). The event append runs deliberately AFTER the commit (a subscriber never sees an uncommitted event, story 7-2's ordering obligation), so the window is between the store COMMIT and the durable log append. evidence: The round's single DEFER: a PRE-EXISTING window the old autocommit set_state path shared verbatim (state commit → event append had the same gap); the 15-6 extraction into transition_with_backing_snapshot made it VISIBLE but did not widen it. Not a regression of this story — closing it means either folding the event append into the store transaction (durable log as a store write — an architecture change to AD-12's file-based event log) or a compensating state-revert on append failure (its own partial-failure window); both are design decisions for a focused story, not review patches. Stated honestly in docs/architecture.md's concurrency section. resolved: story 16-3 (spec-16-3-transition-append-compensation; PR #302, 2026-10-18) — a failed post-commit event append now compensates the row back to prior with the Log error naming the compensation; a failed compensation names both failures and leaves the row honestly at new; the success path is byte-identical. docs/architecture.md's concurrency section now states the compensated semantics.

Deferred from: three-layer review of spec-15-6 (2026-10-17)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
