+++
id = "asm-4n4cds"
kind = "assumption"
title = "a read-only engine plan for Policy breaches, sharing helpers with the write"
created = "2026-12-08"
links = ["depends_on:int-9er2nz"]
supersedes = ["asm-ddz45k"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/mod.rs", "crates/hekma-engine/src/domain/policy_breach_plan.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-engine/src/lib.rs", "crates/hekma/src/cli/breach_confirm.rs", "crates/hekma/src/cli/budget.rs", "crates/hekma/src/cli/fanout.rs", "crates/hekma/src/cli/mod.rs", "crates/hekma/src/cli/policy.rs", "crates/hekma/src/lib.rs", "crates/hekma/tests/budget_cli.rs", "crates/hekma/tests/policy_cli.rs", "docs/RELEASE_NOTES.md", "docs/commands.md", "docs/policies.md"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "design", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "perf", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "verification", "windows"]
confidence = 0.8
leash = 2
+++

Policy dry runs report no `fired`, so a read-only engine plan (Engine::plan_policy_breaches, and one for a delete) lives in a new file, domain/policy_breach_plan.rs, and uses the same re-arm rule as the budget dry run (governance::rearm over the Run's own level). registry_policy.rs and limits.rs were edited too, to share helpers and to price a child's dollar limit as the write does.

Assumed: a new read-only engine plan

Supersedes asm-ddz45k, brought up to the code at 8b0fbbc4. Not accepted or rejected.
