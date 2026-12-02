+++
id = "int-bbehnk"
kind = "intent"
title = "Deferred: AD-21 option (b) — the opentelemetry + opentelemetry-otlp crate family"
created = "2026-12-02"
supersedes = ["int-y1h4ht"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@AD-21 option (b) — the opentelemetry + ... 165650ff#35ce000f"
+++

source_spec: sprint-change-proposal-2026-10-23-adoptability.md §4.6 (full otel SDK / gRPC transport) summary: AD-21 option (b) — the opentelemetry + opentelemetry-otlp crate family — stays rejected for v1 and recorded as the standing alternative behind the hand-rolled OTLP/HTTP+JSON exporter. evidence: AD-21's alternatives paragraph (ARCHITECTURE-SPINE.md). Trigger: a real traces consumer (post-19.4) or a vendor must-have the hand-rolled path cannot meet. 19-4 (2026-11-13): kept deferred. The per-call records now exist and are readable (hekma calls, GET /v0/calls), but no traces consumer or vendor must-have has appeared; the trigger stands.

Deferred from: sprint-change-proposal-2026-10-23-adoptability (correct-course, Batch, 2026-10-23)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
