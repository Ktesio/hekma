+++
id = "int-ek82xf"
kind = "intent"
title = "Story 23.3: Inbound OTLP and `observed` Runs (AD-28)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 23: Attach and Wire Control.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: OTLP/HTTP+JSON receiver at `/v1/metrics` under the announce-scoped credential; `hekma.run.external_id` and `hekma.label.*` attributes create or update `observed` Runs. (line 1604)
ac2: `gen_ai.client.token_usage` enters the ledger as `telemetry-reported`, always `estimated`. (line 1606)
ac3: Protobuf / gRPC stay deferred; the docs show a Collector translating. (line 1607)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1603)
