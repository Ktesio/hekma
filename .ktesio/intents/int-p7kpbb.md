+++
id = "int-p7kpbb"
kind = "intent"
title = "Deferred: The /v0/events Selector filter evaluates each event's subject Run against its CURRENT labels (sna..."
created = "2026-12-02"
supersedes = ["int-zcmdvm"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The /v0/events Selector filter evaluates ... 4b6c0383#18f744e8"
+++

source_spec: spec-21-5-hekma-ps.md (Design Notes: SSE ids, filter and resume) summary: The /v0/events Selector filter evaluates each event's subject Run against its CURRENT labels (snapshot first, one store read when absent) — labels-at-event-time is not stored anywhere, so a Run whose labels changed between the event and the stream's delivery delivers against the new set. Documented as a limitation in docs/control-api.md; no data exists to do better. evidence: hekma-host/src/control/sse.rs (passes_selector), Engine::event_subject_labels. Trigger: a Host report of a surprising filter decision, or a story that stores labels-at-event-time.

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
