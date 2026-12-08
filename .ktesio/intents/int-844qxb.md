+++
id = "int-844qxb"
kind = "intent"
title = "Deferred: PARKED_RUNS_SQL returned every active or silent Run under a stand, including Runs with no wire pa..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The parked read spared observed Runs, who... 3a1d48fe#71141074"
+++

The parked read spared observed Runs, whose calls are never parked (review of PR #513). source_spec: docs-port findings item 25, review of PR #513 summary: PARKED_RUNS_SQL returned every active or silent Run under a stand, including Runs with no wire path or depth observed. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (PARKED_RUNS_SQL). resolved: the final select keeps only Runs with a wire path and a depth other than observed (the walk still goes through them); an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them now pins an observed child being swept under a hold 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
