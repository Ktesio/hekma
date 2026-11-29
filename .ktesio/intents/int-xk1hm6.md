+++
id = "int-xk1hm6"
kind = "intent"
title = "Deferred: A live Run's wire fence does not lift when its ceiling is raised"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-2-the-wire-fence...#019faed1"
+++

source_spec: spec-19-2-the-wire-fence-block-breach-action.md (Design Notes: when the fence lifts) summary: A live Run's wire fence does not lift when its ceiling is raised; it lifts only when the Run ends (the next Run re-checks the ceiling at start). Live un-fencing needs a trigger on config write that clears the block reasons whose ceilings now sit above the totals, alongside the within-Run latch re-arm. evidence: crates/hekma-engine/src/metering/fence.rs (bits are only ever set; the fence lives with the listener); readiness 2026-10-30 finding (refuted to low), option 1 taken. Trigger: st...

Deferred from: Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
