+++
id = "int-9w7sss"
kind = "intent"
title = "Deferred: No live tail of per-call records"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-4-per-call-recor...#8fc502dc"
+++

source_spec: spec-19-4-per-call-records-for-hosts.md (Design Notes: No subscription, on purpose) summary: No live tail of per-call records; a Host follows calls through the committed usage event (it carries the call id) and polls view=problems or disposition=block for refusals. evidence: store/calls_read.rs reads pages only; no event or SSE frame was added. Trigger: a Host asking to follow calls without polling (it also decides an insertion sequence that survives segment rotation).

Deferred from: From spec-19-4 (per-call records for Hosts) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
