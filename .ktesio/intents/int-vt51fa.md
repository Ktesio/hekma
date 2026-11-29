+++
id = "int-vt51fa"
kind = "intent"
title = "23.3: Inbound OTLP and observed Runs (AD-28)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 23.3: Inbound OTLP and observed Runs (AD-28)#6c65aaf7"
+++

OTLP/HTTP+JSON receiver at /v1/metrics under the announce-scoped credential; hekma.run.external_id and hekma.label.* attributes create or update observed Runs. gen_ai.client.token_usage enters the ledger as telemetry-reported, always estimated. Protobuf / gRPC stay deferred; the docs show a Collector translating.

Part of: Epic 23: Attach and Wire Control

Acceptance checks:
ac1: OTLP/HTTP+JSON receiver at /v1/metrics under the announce-scoped credential; hekma.run.external_id and hekma.label.* attributes create or update observed Runs. (line 1604)
ac2: gen_ai.client.token_usage enters the ledger as telemetry-reported, always estimated. (line 1606)
ac3: Protobuf / gRPC stay deferred; the docs show a Collector translating. (line 1607)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1603)
