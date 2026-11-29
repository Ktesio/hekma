+++
id = "int-4n55mr"
kind = "intent"
title = "Deferred: A record_transition failure AFTER the → starting store transaction commits leaves the state com..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-15-6-memory-atomici...#14356446"
+++

source_spec: spec-15-6-memory-atomicity.md (review round 1, 2026-10-17) summary: A record_transition failure AFTER the → starting store transaction commits leaves the state committed with its transition EVENT unrecorded (no instance.log append, no bus publish, no attributed capture line) — the start then aborts with EngineError::Log while the row says starting (reconciled to failed only by a later adoption/reaper pass). The event append runs deliberately AFTER the commit (a subscriber never sees an uncommitted event, story 7-2's ordering obligation), so the window is between the store C...

Deferred from: Deferred from: three-layer review of spec-15-6 (2026-10-17)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
