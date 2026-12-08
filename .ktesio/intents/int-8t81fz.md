+++
id = "int-8t81fz"
kind = "intent"
title = "Deferred: A live Run's wire fence does not lift when its ceiling is raised"
created = "2026-12-08"
supersedes = ["int-9bce0a"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A live Run's wire fence does not lift whe... 86340b6d#becdd50f"
+++

source_spec: spec-19-2-the-wire-fence-block-breach-action.md (Design Notes: when the fence lifts) summary: A live Run's wire fence does not lift when its ceiling is raised; it lifts only when the Run ends (the next Run re-checks the ceiling at start). Live un-fencing needs a trigger on config write that clears the block reasons whose ceilings now sit above the totals, alongside the within-Run latch re-arm. evidence: crates/hekma-engine/src/metering/fence.rs (bits are only ever set; the fence lives with the listener); readiness 2026-10-30 finding (refuted to low), option 1 taken. Trigger: story 21.6 (hekma budget, the within-Run latch re-arm) — clear the matching fence reasons in the same change. resolved: story 21-6 (spec-21-6-selectors-and-hekma-budget.md: every raise path — hekma budget set, an instance budget.*/cost.rate.* config write, a Policy change — runs the one runs::limits::re_arm pass, which clears the matching fence reasons per reason through WireFence::clear; docs/hosting.md and docs/commands.md fence sections updated) 2026-11-12

Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
