+++
id = "asm-4j34me"
kind = "assumption"
title = "keep the Rust-side parked filter; revisit only if a fleet parks tens of thousands of active Runs at once"
created = "2026-12-08"
links = ["depends_on:int-m06vn1"]
supersedes = ["asm-42yng7"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/registry_limits_tests.rs", "crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/dispositions_tests.rs", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/limits.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/hosting.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "perf", "review", "ruling", "stacked-prs", "sweep", "unattended"]
confidence = 0.8
leash = 50
+++

The sweep filters parked Runs in Rust after the unchanged indexed reads, asking each read for the batch plus the parked count so parked Runs cannot starve the batch. The parked set comes from one recursive query over FOUR stands (hold reasons, pause latches on non-owners, a pause latched on an agent's own Run and not lifted by a resume, paused agents), filtered to Runs that can reach the proxy.

Assumed: keep; revisit only if a fleet parks tens of thousands of active Runs at once

Supersedes asm-42yng7, brought up to the code at 8b0fbbc4. Not accepted or rejected.
