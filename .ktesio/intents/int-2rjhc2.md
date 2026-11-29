+++
id = "int-2rjhc2"
kind = "intent"
title = "Story 20.1: OTLP telemetry export (FR-46, AD-21)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 20: Adoptability.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Opt-in, off by default: a configured collector endpoint turns export on and nothing else does — no configuration, no egress, asserted by test (the §6 amendment's default). (line 1341)
ac2: Hand-rolled OTLP/HTTP+JSON exporter in `hekma-host` (`src/otlp/`), zero new runtime deps (NFR-8); reads the public event bus read-only; derives metrics from the AD-14 payloads; never blocks supervision (bounded POSTs, surfaced drops, `hekma.otlp.dropped`). (line 1343)
ac3: Semconv-first naming (`gen_ai.client.token_usage`, `gen_ai.client.operation_duration` once 19.4 exists) with `hekma.*` only where no semconv exists; every currency metric carries `estimate_state: estimated|reconciled` (AD-8 extension). (line 1346)
ac4: Config on one surface (`--otlp-endpoint`, `--otlp-headers` with `secret:NAME`, bounded flush interval); versioned exposition documented in `docs/telemetry.md` (`otlp-metrics v1`). (line 1349)
ac5: No content, no secrets: the FR-14/FR-43 no-leak matrix extends to the export path. (line 1351)
ac6: Grafana/Datadog ingest proven in CI against a collector fixture, not asserted from spec compliance. (line 1352)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1340)
