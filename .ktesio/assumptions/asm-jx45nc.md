+++
id = "asm-jx45nc"
kind = "assumption"
title = "Past an ended Run only the agent's own pause or budget pause reaches"
created = "2026-12-08"
links = ["depends_on:int-jdp8bh"]
supersedes = ["asm-95jdqj"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "unattended"]
confidence = 0.85
leash = 2
+++

For status and release, past an ended Run only a paused process-owning Run counts; an Operator hold on a non-ended Run above an ended Run does not reach the Runs beneath the ended one. For parking and the sweep, a budget `pause` latched on the agent's own Run also reaches past an ended Run, since it is read by instance.

Assumed: only the agent's own pause and budget pause see through an ended Run

Supersedes asm-95jdqj, brought up to the code at 8b0fbbc4. Not accepted or rejected.
