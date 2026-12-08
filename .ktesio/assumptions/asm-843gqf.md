+++
id = "asm-843gqf"
kind = "assumption"
title = "Being opened, a heartbeat, a call, a hold lift or a live Lease all count as busy beneath, within the idle w..."
created = "2026-12-08"
links = ["depends_on:int-0m56ax"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "design", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "runs", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "ux", "verification", "windows"]
confidence = 0.85
leash = 2
+++

Being opened, a heartbeat, a call, a hold lift or a live Lease all count as busy beneath, within the idle window
