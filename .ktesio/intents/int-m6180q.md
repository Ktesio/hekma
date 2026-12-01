+++
id = "int-m6180q"
kind = "intent"
title = "Deferred: hekma.run.anomalies counts a flag once when a Run gains it"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-5-otlp-metrics-v...~4#2b2fd251"
+++

source_spec: spec-24-5-otlp-metrics-v2.md (Design: run-keyed Anomaly tracking) summary: hekma.run.anomalies counts a flag once when a Run gains it; the exporter keeps each open Run's current flags (only Runs with a flag) and forgets a Run when it ends, so memory grows with the number of open Runs carrying an Anomaly. evidence: crates/hekma-host/src/otlp/v2.rs (run_anomalies). Trigger: the Run-scale benchmark (24-4) measuring exporter memory.

Deferred from: From spec-24-5 (otlp-metrics v2) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
