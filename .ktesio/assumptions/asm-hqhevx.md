+++
id = "asm-hqhevx"
kind = "assumption"
title = "exit 0"
created = "2026-12-05"
links = ["depends_on:int-9er2nz"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/mod.rs", "crates/hekma-engine/src/domain/policy_breach_plan.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-engine/src/lib.rs", "crates/hekma/src/cli/breach_confirm.rs", "crates/hekma/src/cli/budget.rs", "crates/hekma/src/cli/fanout.rs", "crates/hekma/src/cli/mod.rs", "crates/hekma/src/cli/policy.rs", "crates/hekma/src/lib.rs", "crates/hekma/tests/budget_cli.rs", "crates/hekma/tests/policy_cli.rs", "docs/RELEASE_NOTES.md", "docs/commands.md", "docs/policies.md"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "perf", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "ux", "verification", "windows"]
confidence = 0.85
leash = 2
+++

A declined confirmation exits 0 with 'Nothing was changed.' like the Selector confirmation does

Assumed: exit 0
