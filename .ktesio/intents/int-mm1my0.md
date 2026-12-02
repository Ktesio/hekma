+++
id = "int-mm1my0"
kind = "intent"
title = "Deferred: Ended-Run compaction (a compacted-Run rollup, then deleting runs detail rows), the calls store an..."
created = "2026-12-02"
supersedes = ["int-bwyjdx"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Ended-Run compaction (a compacted-Run rol... c544e3f2#c225f152"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (AD-27 scope) summary: Ended-Run compaction (a compacted-Run rollup, then deleting runs detail rows), the calls store and the published snapshot are not in this story: they need the runs table (21.2), the shared proxy (23.1) and the snapshot publisher (21.2). evidence: readiness resolution 2026-10-30 names 21.2 for the snapshot publisher and 23.1 for the calls store; usage_rollup_run is keyed by (instance, run id) until runs exists. Trigger: story 21.2 (re-key the per-Run rollup by run and add the compaction window), 23.1 (calls store). 19-4 (2026-11-13): the calls store's read half is resolved (the read port, Engine::list_calls/call, /v0/calls, hekma calls). Rotation and retention stay with story 24.4. partly resolved by story 21-2 (2026-11-02): the snapshot publisher ships; usage_rollup_run stays keyed (instance, run) and becomes a subtree total (each ancestor under its own instance). Still open: ended-Run compaction and the retention window. New trigger: story 21.5 (hekma ps --all and the retention window it lists against). resolved-in-part by story 21-5 (2026-11-12): the window's default and its READ-side meaning land (ENDED_RUN_RETENTION_DAYS = 7 bounds both hekma ps views; docs/runs.md). The configurable knob and compaction (deleting detail rows into compacted rollups) stay with 24.4 — one mechanism, one owner; a knob with no enforcement behind it would hide rows without removing them. New trigger: story 24.4.

Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
