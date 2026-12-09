+++
id = "int-302mfy"
kind = "intent"
title = "Deferred: runs_kept_from_below has no limit and runs on the writer every 5 seconds, and again for run show ..."
created = "2026-12-09"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The sweep reads every busy Run each tick ... fa00854e#61b8a120"
+++

The sweep reads every busy Run each tick to find what it must keep. source_spec: intent int-0m56ax (adversarial review) summary: runs_kept_from_below has no limit and runs on the writer every 5 seconds, and again for run show of a silent Run and for a listing with one. Measured on synthetic tables (Python's SQLite, so approximate): 0.4-0.9 ms at 10k busy open Runs, 5-9 ms at 100k, 49-102 ms at 1M. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (KEPT_FROM_BELOW_SQL). An index on open child Runs would need a migration. Trigger: a fleet with hundreds of thousands of busy Runs.

Deferred from: Children end with any parent (int-0m56ax, 2026-12-08)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at cc2c77482249
