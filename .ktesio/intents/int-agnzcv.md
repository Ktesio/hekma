+++
id = "int-agnzcv"
kind = "intent"
title = "Deferred: A detached child that exits long after its handle dropped is reaped only once at drop"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-epic-12-durable-det...~4#2e9263f3"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: A detached child that exits long after its handle dropped is reaped only once at drop — a long-lived embedding host can accumulate zombie entries until the host exits (kt CLI processes exit immediately, so CLI usage is unaffected). evidence: epic-12 step-04 edge-case-hunter (round 1, 2026-09-15) — a lazy-reaper arm in the backend (poll detached children this process spawned) is a small design task for an embedding-focused story. resolved: 2026-09-22 hardening batch — the detached arm of UnixProcess::drop hands a sti...

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
