+++
id = "dec-jm5562"
kind = "decision"
title = "Architecture: AD-28 — Inbound OTLP: the host receives telemetry for observed Runs and the OTel announce c..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-28 — Inbound OTLP: the host recei...#d3c373e0"
+++

- **Binds:** FR-19, FR-51, FR-52; AD-7, AD-20, AD-21, AD-25, AD-27; PRD §6.
- **Prevents:** each story inventing its own receiver, attribute names and usage source for `observed` Runs; telemetry-reported usage bypassing the AD-7 pipeline.
- **Rule:** the Service Host serves an OTLP/HTTP+JSON receiver at `/v1/metrics` on the Control API listener, under the announce-scoped credential (AD-20 matrix); binary protobuf and gRPC are Deferred behind a named trigger, and an OpenTelemetry Collector in front translates. A resource attribute `hekma.run.external_id` (plus `hekma.label.*`) identifies the Run, creating or updating an `observed` Run with its Lease (no Run Key is issued on this channel). Usage comes only from `gen_ai.client.token_usage` and enters the AD-7 pipeline as a third Metering Source value (`telemetry-reported`, always `estimated`) through the store writer. Nothing else from inbound telemetry is stored.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
