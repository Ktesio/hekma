+++
id = "asm-amq97k"
kind = "assumption"
title = "keep; if LAST SEEN must stay call-only, add a separate idle-from column instead"
created = "2026-12-03"
links = ["depends_on:int-m06vn1"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/registry_limits_tests.rs", "crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/dispositions_tests.rs", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/limits.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/hosting.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "perf", "review", "ruling", "stacked-prs", "sweep", "unattended"]
confidence = 0.7
leash = 50
+++

A lift (release, resume, or a re-arm that clears a pause latch) records the lift time as last_activity_at for every Run it frees, so the idle window restarts there; a Run that holds a Lease keeps its Lease rule (heartbeats are never parked)

Assumed: keep; if LAST SEEN must stay call-only, add a separate idle-from column instead
