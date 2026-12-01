+++
id = "int-3d1yq5"
kind = "intent"
title = "Deferred: Held calls and wire dispositions have no OTLP counter"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-5-otlp-metrics-v...~2#ffa1b55c"
+++

source_spec: spec-24-5-otlp-metrics-v2.md (Records: 23-4's counters) summary: Held calls and wire dispositions have no OTLP counter; 23-4 excluded them without promising a shape here. evidence: crates/hekma-host/src/otlp/v2.rs. Trigger: an Operator asking for held-call telemetry.

Deferred from: From spec-24-5 (otlp-metrics v2) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
