+++
id = "int-6cj0sj"
kind = "intent"
title = "Deferred: Drained usage is one acked writer job per event, so a drain pass of N events costs N batch transa..."
created = "2026-12-02"
supersedes = ["int-thxfgt"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Drained usage is one acked writer job per... f1179902#25315371"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (Design Notes: batching) summary: Drained usage is one acked writer job per event, so a drain pass of N events costs N batch transactions; the 512-event / 250 ms batching only applies to unacked jobs, whose first producer is the shared proxy's per-call records. A drain pass could submit its events as one job with per-event SAVEPOINTs and keep the park-and-retry per event. evidence: supervisor/usage.rs (ingest_usage per event; the drains break on the first failed event); the bench (store::writer::tests::bench) measures the per-job cost. Trigger: story 24.4's scale benchmark, or a measured drain stall above the FR-10 bound.

Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
