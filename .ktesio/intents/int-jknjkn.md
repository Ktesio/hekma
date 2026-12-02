+++
id = "int-jknjkn"
kind = "intent"
title = "Deferred: Per-usage-event cost in the UsageUpdate engine payload"
created = "2026-12-02"
supersedes = ["int-vb77re"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Per-usage-event cost in the UsageUpdate e... c23778ff#a4a9823a"
+++

source_spec: spec-20-1-otlp-telemetry-export.md (three-layer review, 2026-10-25: cost series from ordinary usage) summary: Per-usage-event cost in the UsageUpdate engine payload — an additive cost field on UsageUpdateEvent (the engine already computes derived cost per commit for enforcement) that lets the OTLP exporter feed hekma.usage.cost from EVERY usage event instead of only cumulative-scope dollar breaches, so an instance that never breaches its cap still exports a cost series. evidence: crates/hekma-host/src/otlp/payload.rs observe (the BudgetBreach arm is the only cost feed — the Cumulative-scope gate); docs/telemetry.md "The cost-series limitation" names the gap honestly. Engine-side additive field (no shape break; serde default + skip_serializing_if like the 3-3 dollar fields). Trigger: a consumer needs cost series without dollar breaches.

Deferred from: implementation of spec-20-1-otlp-telemetry-export (2026-10-25)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
