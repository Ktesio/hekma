+++
id = "int-97b1pj"
kind = "intent"
title = "Deferred: An agent that re-emits a self-reported usage line it first emitted before an adoption is counted ..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-1-the-store-writ...~3#88c13744"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (Design Notes: launch generation) summary: An agent that re-emits a self-reported usage line it first emitted before an adoption is counted again, because the adoption bumped the launch generation in the dedup key. The engine itself never re-reads such a line (the drain anchors at end of file on adoption), and the error is an overcount, AD-8's safe direction. evidence: store/run_store_sqlite.rs (idx_usage_events_dedup on instance, run, generation, sequence); supervisor/reaper.rs bumps the generation at adoption. Trigger: story...

Deferred from: Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
