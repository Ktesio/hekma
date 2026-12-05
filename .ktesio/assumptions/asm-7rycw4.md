+++
id = "asm-7rycw4"
kind = "assumption"
title = "Restart them all"
created = "2026-12-05"
links = ["depends_on:int-jdp8bh"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "unattended"]
confidence = 0.85
leash = 2
+++

An agent's resume restarts the idle window of every open Run beneath it that the pause held or that reaches the proxy, read through ended Runs, instead of reading parked_runs after the agent's Run is already active (which missed Runs parked only by the pause).

Assumed: Restart them all
