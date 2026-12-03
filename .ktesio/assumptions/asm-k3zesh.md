+++
id = "asm-k3zesh"
kind = "assumption"
title = "keep; add parent-held/parent-released only if Operators need to tell the two apart in events"
created = "2026-12-03"
links = ["depends_on:int-m06vn1"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/registry_limits_tests.rs", "crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/dispositions_tests.rs", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/limits.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/hosting.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "perf", "review", "ruling", "stacked-prs", "sweep", "unattended"]
confidence = 0.75
leash = 50
+++

The hold and release cascades reuse the pause cascade's causes parent-paused and parent-resumed rather than new cause strings; the resume cascade now leaves held a child under its own hold or a still-held ancestor, and a release under a still-held ancestor leaves the Run held

Assumed: keep; add parent-held/parent-released only if Operators need to tell the two apart in events
