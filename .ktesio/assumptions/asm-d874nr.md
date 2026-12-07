+++
id = "asm-d874nr"
kind = "assumption"
title = "A budget pause whose transition committed but whose signal failed counts as not having paused the agent: a ..."
created = "2026-12-07"
links = ["depends_on:int-n2jn9c"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src", "crates/hekma-engine/tests", "crates/hekma-host/src/control", "crates/hekma/src/cli", "crates/hekma/tests/hold_cli.rs", "docs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "verification", "windows"]
confidence = 0.75
leash = 2
+++

A budget pause whose transition committed but whose signal failed counts as not having paused the agent: a resume does not lift its parking.
