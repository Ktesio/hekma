+++
id = "asm-95jdqj"
kind = "assumption"
title = "Only the agent's pause sees through an ended Run"
created = "2026-12-05"
links = ["depends_on:int-jdp8bh"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "unattended"]
confidence = 0.85
leash = 2
+++

Past an ended Run only a paused process-owning Run counts; an Operator hold on a non-ended Run ABOVE an ended Run does not reach the Runs beneath the ended one (today's behaviour kept).

Assumed: Only the agent's pause sees through an ended Run
