+++
id = "dec-j1cms4"
kind = "decision"
title = "Rejected: Keep the proxy unchanged; log an open ledger entry"
created = "2026-12-08"
links = ["depends_on:int-jdp8bh"]
supersedes = ["asm-97vrm7"]
paths = ["CHANGELOG.md", "_bmad-output/implementation-artifacts/deferred-work.md", "crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/lease_stand_tests.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-engine/src/ports/run_store.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/store/runs_sqlite/tests.rs", "docs/RELEASE_NOTES.md", "docs/announce.md", "docs/metering-proxy.md", "docs/runs.md"]
tags = ["ai-55", "ci", "coverage", "docs", "docs-currency", "docs-port", "docs-port-findings", "enforcement", "fixtures", "hot-path", "leases", "merge", "merge-gate", "merge-order", "metering", "perf", "proxy", "retention", "review", "ruling", "schema", "stacked-prs", "status-done", "sweep", "unattended"]
+++

Overturned by Islam's ruling of 2026-12-05: an agent's pause parks its Runs' calls at the metering proxy (now dec-q1pz3e), and the code does so since 1d7bf7e9. Settled as rejected on Islam's answer of 2026-12-08; nothing to revert.

The agent's pause is not added to the metering proxy's call disposition: today the proxy parks calls only for an Operator hold or a breach pause latch, and an agent's pause acts on its process (SIGSTOP of the group). The fix keeps the Runs held (status, sweep, release refusal) and logs the proxy question as an open ledger entry for a ruling.

Assumed: Keep the proxy unchanged; log an open ledger entry
