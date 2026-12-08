+++
id = "asm-q27df2"
kind = "assumption"
title = "The drain and resume-command unpark marks are in-memory in the running host, not stored: a host killed mid-..."
created = "2026-12-07"
links = ["depends_on:int-gmt9p5"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs", "crates/hekma-engine/src/domain/supervisor", "crates/hekma-engine/src/metering/proxy/hold.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/tests/metering_proxy.rs", "crates/hekma-engine/tests/serve_host.rs", "crates/hekma-host/src/control", "crates/hekma/src/cli", "crates/hekma/tests/hold_cli.rs", "docs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "verification", "windows"]
confidence = 0.8
leash = 2
+++

The drain and resume-command unpark marks are in-memory in the running host, not stored: a host killed mid-drain or mid-resume leaves the agent paused and the next host parks its calls.
