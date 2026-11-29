+++
id = "int-y2zj9h"
kind = "intent"
title = "Deferred: The per-instance history reads still return a whole history: resync_events keeps its per-family c..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-1-the-store-writ...#2c3bb73a"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (Design Notes: the outbox in state.db; the resync cursor) summary: The per-instance history reads still return a whole history: resync_events keeps its per-family count cursor (a position is a row ordinal, so the read walks the instance's rows in keyset pages and skips the prefix in memory), and transition_events / budget_breach_events return every row. The same is true of classify_pause_kind, which scans the transition history for the last pause under the coarse locks. The O(history) cost is unchanged from the file reads they...

Deferred from: Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
