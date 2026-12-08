+++
id = "int-rnqskq"
kind = "intent"
title = "Deferred: ops::move_to runs parked_below before the end and restart_idle after it, each calling parked_runs()"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Each end of a Run with open children read... 5359af1f#be3b1a36"
+++

Each end of a Run with open children reads the parked set twice (verification pass on PR #513; not fixed). source_spec: docs-port findings item 25, verification of 9e9d13dd summary: ops::move_to runs parked_below before the end and restart_idle after it, each calling parked_runs(); the sweep can end up to 500 Runs a tick, though only Runs with open children pay it (one indexed read decides). Passing the sweep's own parked set through move_to would touch every end path. evidence: crates/hekma-engine/src/domain/runs/ops.rs (move_to_with), crates/hekma-engine/src/domain/runs/lease.rs. Trigger: a perf-budgets run that shows the sweep's end pass, or the partial-index entry above.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
