+++
id = "int-wnpt2a"
kind = "intent"
title = "Deferred: The OpenTelemetry announce channel is not built"
created = "2026-12-08"
supersedes = ["int-06v79y"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The OpenTelemetry announce channel is not... 8392c68d#2e53f7b4"
+++

source_spec: spec-23-2-self-announce-run-identities-and-leases.md (Design Notes: the OTel channel) summary: The OpenTelemetry announce channel is not built; the announce job's claim shape (AnnounceClaim) is what it will send. evidence: domain/runs/announce.rs. Trigger: story 23.3. resolved: story 23-3 (inbound OTLP announces through the same job: domain/runs/telemetry.rs calls announce with an AnnounceClaim) 2026-12-01

Deferred from: From spec-23-2 (announce and Leases) — build, 2026-11-13
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
