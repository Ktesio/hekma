+++
id = "int-97jbyd"
kind = "intent"
title = "Deferred: usage_events.instance_id is nullable since schema 12, and SQLite treats NULLs as distinct in a UN..."
created = "2026-12-02"
supersedes = ["int-w5vb0s"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@usage_events.instance_id is nullable sinc... b8ba8066#d436111a"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (AI-55 adversarial review, finding 7) summary: usage_events.instance_id is nullable since schema 12, and SQLite treats NULLs as distinct in a UNIQUE index, so a self-reported row with no instance would never dedup against its replay. Nothing writes an instance-less row yet. evidence: store/run_store_sqlite.rs (idx_usage_events_dedup on instance, run, generation, sequence). Trigger: the first instance-less writer (story 21.2's Runs or 23.1's proxied usage) — key instance-less rows on (run, generation, sequence) or require a call id. re-deferred by story 21-2 (2026-11-02): child Runs' rows carry the hosting instance, so 21.2 writes no instance-less usage. New trigger: story 23.1.

Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
