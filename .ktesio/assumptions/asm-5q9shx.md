+++
id = "asm-5q9shx"
kind = "assumption"
title = "keep; narrow to a Run Key only if telemetry-only Runs under a hold should be swept"
created = "2026-12-03"
links = ["depends_on:int-m06vn1"]
paths = ["_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs/bindings.rs", "crates/hekma-engine/src/domain/runs/bindings/tests.rs", "crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/announce.md"]
tags = ["ai-55", "ci", "coverage", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "perf", "review", "ruling", "stacked-prs", "sweep", "unattended"]
confidence = 0.75
leash = 50
+++

A Run can reach the metering proxy, so a hold or pause above it parks it, when it has a wire path, a Lease, or an active Run Key; the parked read and the hold cascade both use this one rule (REACHES_PROXY_SQL), so a Run labelled held is exactly a Run the sweep spares, and a telemetry-only observed Run with a Lease is spared too

Assumed: keep; narrow to a Run Key only if telemetry-only Runs under a hold should be swept
