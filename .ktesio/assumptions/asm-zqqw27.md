+++
id = "asm-zqqw27"
kind = "assumption"
title = "A Run is inside a paused agent when its instance's open process-owning Run is held: every Run inside an age..."
created = "2026-12-05"
links = ["depends_on:int-q30kcv"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/metering/proxy/hold.rs", "crates/hekma-engine/tests/metering_proxy.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/commands.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "bug", "ci", "cli", "coverage", "cross-os", "detach", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "handoff", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "test", "unattended", "verification", "windows"]
confidence = 0.85
leash = 2
+++

A Run is inside a paused agent when its instance's open process-owning Run is held: every Run inside an agent carries the agent's instance, so the check is one owner lookup per call and covers Runs beneath an ended Run.
