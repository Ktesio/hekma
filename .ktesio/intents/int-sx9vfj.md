+++
id = "int-sx9vfj"
kind = "intent"
title = "Deferred: Exact cumulative accuracy after a bus lag/crash"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: sprint-change-proposal-2...~11#4d081a7c"
+++

source_spec: sprint-change-proposal-2026-10-23-adoptability.md §4.6 (ledger-sourced exporter re-derivation) summary: Exact cumulative accuracy after a bus lag/crash — re-deriving counters from the Usage Ledger instead of bus accumulation — is deferred; v1 surfaces drops honestly (hekma.otlp.dropped, restart note) per AI-18. evidence: the bus contract's at-most-once crash-window semantics (crates/hekma-engine/src/domain/bus.rs:50-68); AD-21's "No durable telemetry persistence" rule. Trigger: a metrics consumer requires lossless-grade figures despite the surfaced-drop honesty.

Deferred from: Deferred from: sprint-change-proposal-2026-10-23-adoptability (correct-course, Batch, 2026-10-23)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
