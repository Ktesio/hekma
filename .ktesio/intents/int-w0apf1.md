+++
id = "int-w0apf1"
kind = "intent"
title = "Deferred: Low follow-ups from the second review pass"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-5-hekma-ps.md (i...#7534e969"
+++

source_spec: spec-21-5-hekma-ps.md (independent review round 2 — READY with follow-ups) summary: Low follow-ups from the second review pass. (1) A long, lazily drained SSE replay can overflow the 1,024-slot event ring; the handover then emits a lagged frame whose skipped count covers events the client already received (nothing lost or duplicated, the frame is wrong) — heal a resume-mode lag by re-reading the outbox. (2) While a Selector filters out a long run of replayed events, the replay loop never checks for shutdown. (3) With a Selector the view arms no longer use their partial inde...

Deferred from: Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
