+++
id = "int-yv7pzw"
kind = "intent"
title = "Deferred: hekma.run.anomalies counts a flag once when a Run gains it"
created = "2026-12-03"
supersedes = ["int-m6180q"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma.run.anomalies counts a flag once wh... 197f52a5#4542fe80"
+++

source_spec: spec-24-5-otlp-metrics-v2.md (Design: run-keyed Anomaly tracking) summary: hekma.run.anomalies counts a flag once when a Run gains it; the exporter keeps each open Run's current flags and forgets a Run when it ends, so memory grows with the number of open Runs it has seen. (Until 2026-12-01 it kept only Runs that carried a flag, so a Run's first event after a restart counted every flag it already had; the exporter now remembers flagless Runs too, so that first event can seed without counting.) evidence: crates/hekma-host/src/otlp/v2.rs (run_anomalies). Trigger: the Run-scale benchmark (24-4) measuring exporter memory.

Deferred from: From spec-24-5 (otlp-metrics v2) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
