+++
id = "int-a1kj07"
kind = "intent"
title = "Deferred: The per-instance history reads still return a whole history: resync_events keeps its per-family c..."
created = "2026-12-02"
supersedes = ["int-y2zj9h"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The per-instance history reads still retu... 7eaa064b#cd1a3939"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (Design Notes: the outbox in state.db; the resync cursor) summary: The per-instance history reads still return a whole history: resync_events keeps its per-family count cursor (a position is a row ordinal, so the read walks the instance's rows in keyset pages and skips the prefix in memory), and transition_events / budget_breach_events return every row. The same is true of classify_pause_kind, which scans the transition history for the last pause under the coarse locks. The O(history) cost is unchanged from the file reads they replace, but AD-27 says every list read is keyset-paginated with a bounded page. evidence: crates/hekma-engine/src/domain/resync.rs (read_committed), Registry::transition_events / breach_events, supervisor/lifecycle.rs (classify_pause_kind). Trigger: story 21.5 (hekma ps, the first keyset-paged listing and Control API pagination) — add a row-id cursor to the per-instance event reads and a "last transition into state" query. re-deferred by story 21-5 (2026-11-12): hekma ps never reads per-instance event history (the listing reads runs/labels/run_policy/rollups/latches only, and the SSE replay reads the outbox, already seq-keyset) — the trigger did not fire. New trigger: story 24.4's scale pass, or the first paging consumer of per-instance events.

Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
