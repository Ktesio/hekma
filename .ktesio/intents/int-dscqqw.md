+++
id = "int-dscqqw"
kind = "intent"
title = "Deferred: A RATIFIED subscriber-active budget is future work"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~16#a5ac6dee"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-5-benchmark-the-performance-budgets.md summary: A RATIFIED subscriber-active budget is future work. NFR-4 is measured (and gated) with ZERO subscribers, while Epic 7 ships a subscription surface; the perf harness now MEASURES the subscriber-active overhead (one active subscriber; CPU/RSS per instance + read p99, with deltas vs the unsubscribed baseline in the report's subscriber_overhead block) but REPORTS it without gating — there is no ratified budget to gate against. A future spec should propose the budget (e.g. a bounded delta ...

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
