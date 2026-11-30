+++
id = "int-t1n7d6"
kind = "intent"
title = "Deferred: gen_ai.client.operation_duration still has no producer: the OTLP exporter reads the event bus, an..."
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-1-otlp-telemetry...~5#7224948e"
+++

source_spec: spec-20-1-otlp-telemetry-export.md, re-pointed by spec-19-4 summary: gen_ai.client.operation_duration still has no producer: the OTLP exporter reads the event bus, and per-call records are not events. evidence: the per-call timings now exist in the calls store (latency_us, upstream_us). Trigger: a Host or Operator asking for latency histograms in OTLP (the producer is then a calls-store read in the exporter or a per-call event).

Deferred from: From spec-19-4 (per-call records for Hosts) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
