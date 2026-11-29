+++
id = "int-4czcq5"
kind = "intent"
title = "Deferred: A set act issues its per-Run calls concurrently, but the engine's coarse registry/supervisor lock..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-6-selectors-and-...~3#8d4fde51"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: Slow verbs on a set) summary: A set act issues its per-Run calls concurrently, but the engine's coarse registry/supervisor locks serialize the stop ladders and drains, so a set's worst case is the sum of its windows; the CLI bounds its wait (10 s + each Run's bound, capped at 10 minutes) and reports that it stopped waiting. evidence: crates/hekma-host/src/control/routes.rs (set_act), crates/hekma/src/cli/fanout.rs (set_wait). Trigger: the lock-model rework (parallel ladders), or an operator report of a set stop outliving th...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
