+++
id = "int-06v79y"
kind = "intent"
title = "Deferred: The OpenTelemetry announce channel is not built"
created = "2026-12-01"
supersedes = ["int-aha2mm"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-2-self-announce-...~4#73c5eb3f"
+++

source_spec: spec-23-2-self-announce-run-identities-and-leases.md (Design Notes: the OTel channel) summary: The OpenTelemetry announce channel is not built; the announce job's claim shape (AnnounceClaim) is what it will send. evidence: domain/runs/announce.rs. Trigger: story 23.3. resolved: story 23-3 (inbound OTLP announces through the same job: domain/runs/telemetry.rs calls announce with an AnnounceClaim) 2026-12-01

Deferred from: From spec-23-2 (announce and Leases) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
