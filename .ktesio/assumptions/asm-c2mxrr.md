+++
id = "asm-c2mxrr"
kind = "assumption"
title = "A budget pause latched while the agent is already paused (a second breach in one pass, an Operator's pause)..."
created = "2026-12-07"
links = ["depends_on:int-n2jn9c"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src", "crates/hekma-engine/tests", "crates/hekma-host/src/control", "crates/hekma/src/cli", "crates/hekma/tests/hold_cli.rs", "docs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "verification", "windows"]
confidence = 0.85
leash = 2
+++

A budget pause latched while the agent is already paused (a second breach in one pass, an Operator's pause) counts as having paused it, so the Operator's resume overrides it too.
