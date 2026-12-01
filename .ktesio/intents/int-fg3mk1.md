+++
id = "int-fg3mk1"
kind = "intent"
title = "Deferred: The counter is per (Run, token type), summed over the batch's points"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-3-inbound-otlp-a...~5#b0512b3f"
+++

source_spec: spec-23-3-inbound-otlp-and-observed-runs.md (Design Notes: one job, and the diff is the idempotence) summary: The counter is per (Run, token type), summed over the batch's points; a client that reports several series per token type (one per model, say) must send all of them in every batch, as cumulative exporters do, or the sum goes down and re-bases. A batch with points for several models prices unpriced unless the Run's Policy sets a flat Rate. evidence: domain/runs/telemetry.rs (ingest). Trigger: a client that sends partial series, or a request for per-model pricing of telem...

Deferred from: From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
