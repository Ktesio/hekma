+++
id = "int-38vhkh"
kind = "intent"
title = "Deferred: The receiver reads OTLP/HTTP+JSON only"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-3-inbound-otlp-a...#c05b5067"
+++

source_spec: spec-23-3-inbound-otlp-and-observed-runs.md (Design Notes: what 23-3 does not do) summary: The receiver reads OTLP/HTTP+JSON only; protobuf and gRPC answer 415 naming the Collector translation (docs/telemetry.md carries the recipe). evidence: crates/hekma-host/src/otlp/intake.rs (is_json). Trigger: a named client or SDK that cannot post OTLP/HTTP+JSON through a Collector.

Deferred from: From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
