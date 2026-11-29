+++
id = "int-bwyjdx"
kind = "intent"
title = "Deferred: Ended-Run compaction (a compacted-Run rollup, then deleting runs detail rows), the calls store an..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-1-the-store-writ...~4#2d6adb69"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (AD-27 scope) summary: Ended-Run compaction (a compacted-Run rollup, then deleting runs detail rows), the calls store and the published snapshot are not in this story: they need the runs table (21.2), the shared proxy (23.1) and the snapshot publisher (21.2). evidence: readiness resolution 2026-10-30 names 21.2 for the snapshot publisher and 23.1 for the calls store; usage_rollup_run is keyed by (instance, run id) until runs exists. Trigger: story 21.2 (re-key the per-Run rollup by run and add the compaction window), 23.1 (cal...

Deferred from: Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
