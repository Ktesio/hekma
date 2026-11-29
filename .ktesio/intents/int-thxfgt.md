+++
id = "int-thxfgt"
kind = "intent"
title = "Deferred: Drained usage is one acked writer job per event, so a drain pass of N events costs N batch transa..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-1-the-store-writ...~2#e2305779"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (Design Notes: batching) summary: Drained usage is one acked writer job per event, so a drain pass of N events costs N batch transactions; the 512-event / 250 ms batching only applies to unacked jobs, whose first producer is the shared proxy's per-call records. A drain pass could submit its events as one job with per-event SAVEPOINTs and keep the park-and-retry per event. evidence: supervisor/usage.rs (ingest_usage per event; the drains break on the first failed event); the bench (store::writer::tests::bench) measures the per-...

Deferred from: Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
