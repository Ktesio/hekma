+++
id = "int-q9hgb1"
kind = "intent"
title = "Deferred: The retention task keeps the diagnostic sink the engine had at open (supervisor.diagnostic_fn() c..."
created = "2026-12-03"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The retention task keeps the diagnostic s... 7bd27e2e#652615f5"
+++

source_spec: docs-port findings item 20 (two-pass review of the engine retention task) summary: The retention task keeps the diagnostic sink the engine had at open (supervisor.diagnostic_fn() captured when the task is spawned), so an embedder that later swaps the sink with Engine::with_diagnostics still gets retention notes on the old one (stderr for a plain Engine::open). with_diagnostics promises "every later diagnostic". The metering proxy had the same gap; the task now carries it into proxy-off engines. evidence: crates/hekma-engine/src/engine.rs (the retention spawn), crates/hekma-engine/src/store/retention_task.rs. Trigger: the next diagnostics change; route background tasks through a shared, swappable sink.

Deferred from: From the docs-port findings, retention and compaction (item 20) — review, 2026-12-02
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
