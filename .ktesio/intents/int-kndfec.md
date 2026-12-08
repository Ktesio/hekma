+++
id = "int-kndfec"
kind = "intent"
title = "Deferred: Both tables are small today (open stands, plus latches of ended Runs until retention deletes them..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The parked read scans run_dispositions an... abbe5de4#41cb4f0e"
+++

The parked read scans run_dispositions and run_latches whole each sweep tick (review of PR #513; not fixed). source_spec: docs-port findings item 25, review of PR #513 summary: Both tables are small today (open stands, plus latches of ended Runs until retention deletes them), but partial indexes on run_dispositions(run_id) WHERE reason = 'hold' and run_latches(run_id) WHERE action = 'pause' would bound the read. They need a schema step, and PR #512 takes schema 31. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (PARKED_RUNS_SQL). Trigger: after #512 lands, or a perf-budgets run that shows the read.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
