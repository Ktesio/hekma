+++
id = "int-26g2q7"
kind = "intent"
title = "Deferred: Each identity in a batch is its own writer job"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-3-inbound-otlp-a...~3#9195c02b"
+++

source_spec: spec-23-3-inbound-otlp-and-observed-runs.md (Design Notes: deferrals) summary: Each identity in a batch is its own writer job; multiple posts are not batched into one job. evidence: crates/hekma-host/src/otlp/intake.rs (metrics_intake), domain/runs/telemetry.rs (ingest). Trigger: a measured writer-load report at Run scale.

Deferred from: From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
