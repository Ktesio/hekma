+++
id = "int-1akfhz"
kind = "intent"
title = 'Deferred: The OTLP exporter does not yet emit a reconciled figure as a new estimate_state="reconciled" point'
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-5-reconciliation...#f3a059c9"
+++

source_spec: spec-19-5-reconciliation-ingestion.md (Telemetry) summary: The OTLP exporter does not yet emit a reconciled figure as a new estimate_state="reconciled" point; the reconciled Run event it would read from exists. evidence: crates/hekma-host/src/otlp/v2.rs. Trigger: a Host asking for reconciled figures in its dashboards.

Deferred from: From spec-19-5 (reconciliation ingestion) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
