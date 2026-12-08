+++
id = "asm-axhw9b"
kind = "assumption"
title = "The schema-32 backfill also leaves parking a latch whose owner Run is still held (a crash out of paused), n..."
created = "2026-12-08"
links = ["depends_on:int-n2jn9c"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src", "crates/hekma-engine/tests", "crates/hekma-host/src/control/routes.rs", "docs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "design", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "ux", "verification", "windows"]
confidence = 0.85
leash = 2
+++

The schema-32 backfill also leaves parking a latch whose owner Run is still held (a crash out of paused), not only one whose agent is paused.
