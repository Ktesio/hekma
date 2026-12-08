+++
id = "asm-s55y2k"
kind = "assumption"
title = "A release that leaves calls parked succeeds and says why (still_parked) rather than being refused, so a rea..."
created = "2026-12-07"
links = ["depends_on:int-gmt9p5"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs", "crates/hekma-engine/src/domain/supervisor", "crates/hekma-engine/src/metering/proxy/hold.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/tests/metering_proxy.rs", "crates/hekma-engine/tests/serve_host.rs", "crates/hekma-host/src/control", "crates/hekma/src/cli", "crates/hekma/tests/hold_cli.rs", "docs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "verification", "windows"]
confidence = 0.8
leash = 2
+++

A release that leaves calls parked succeeds and says why (still_parked) rather than being refused, so a real Operator hold on a paused agent's Run can still be removed.
