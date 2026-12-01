+++
id = "int-z9z6kp"
kind = "intent"
title = "Deferred: Compaction keeps a Run's usage_events rows until O2 is ruled"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-4-scale-substrat...~3#5057ef45"
+++

source_spec: spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (O2: usage events at compaction) summary: Compaction keeps a Run's usage_events rows until O2 is ruled; deleting them would also change what the event resync replays for an instance. evidence: crates/hekma-engine/src/store/retention_sqlite.rs (compact_one). Trigger: Islam's O2 ruling.

Deferred from: From spec-24-4 (scale substrate) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
