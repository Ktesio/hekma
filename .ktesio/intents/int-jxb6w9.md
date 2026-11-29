+++
id = "int-jxb6w9"
kind = "intent"
title = "Deferred: Open-window visibility (B2b, the P9 defer path)"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-2-liveness-unres...~3#c4feb677"
+++

source_spec: spec-18-2-liveness-unresponsive.md (review round 1, 2026-10-24) summary: Open-window visibility (B2b, the P9 defer path) — while a declared window is OPEN (signal failing, not yet expired) the operator has no queryable view of that fact: fleet/show carry the lifecycle state and the last failure cause, not "a liveness window has been open for X ms". Surfacing it needs a new field on the versioned FleetEntry schema (a public wire/JSON surface change — additive, but a schema bump with conformance-report implications), never a silent in-memory-only read. evidence: crates/hekma-...

Deferred from: Deferred from: review round 1 of spec-18-2 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
