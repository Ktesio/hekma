+++
id = "asm-4bdsyg"
kind = "assumption"
title = "Whether any Run of an agent reaches the proxy ignores the agent's own launch Run Key (every launch gets one..."
created = "2026-12-08"
links = ["depends_on:int-n2jn9c"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src", "crates/hekma-engine/tests", "crates/hekma-host/src/control/routes.rs", "docs"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "design", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "ux", "verification", "windows"]
confidence = 0.75
leash = 2
+++

Whether any Run of an agent reaches the proxy ignores the agent's own launch Run Key (every launch gets one), so a self-reported agent with no Run-Key child or wire Run is not told its calls are parked.
