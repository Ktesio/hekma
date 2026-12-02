+++
id = "int-wdrjg2"
kind = "intent"
title = "The store writer and Run-scale storage"
created = "2026-12-02"
supersedes = ["int-gecjyx"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-1-the-store-writer-and-run-scale-storage.md#5d07b150"
+++

Problem: Every state.db write runs synchronously on the Registry's one connection under the coarse Registry → Supervisor mutexes, the AD-7 pipeline is spread over that connection plus three file appends (instance.log, breaches.log, outbox.jsonl) that cannot share a transaction, the breach latch lives in Supervisor memory, usage totals re-scan usage_events on every evaluation, and observed usage collides with itself after an adoption (the per-listener sequence restarts under the resumed run id and is dropped as a replay). None of that holds at Run scale (NFR-4), and Epics 21–24 all build...

Acceptance checks:
ac1: Given an engine, when any registry, lifecycle, spawn-record, memory-backing or usage write happens, then it is committed by the store writer thread, and a write attempted on the Registry's connection fails with SQLite's read-only error.
ac2: Given a usage event that crosses a token ceiling with pause, when the drain commits it, then one transaction holds the usage row, both rollups, the breach row, the latch row and the usage + breach outbox rows; the bus shows usage → breach → transition; and the instance is paused before the drain returns.
ac3: Given a breach already latched for a Run under action A, when a later event re-crosses the same (dimension, scope) under A, then nothing is recorded; when the action is changed to B ≠ A, then the next crossing records one breach under B and executes B — live and after an adoption alike.
ac4: Given a block breach committed by the writer, then the fence is raised before the caller gets the ack, and after an engine restart and adoption the fence is up again from breach_events.
ac5: Given an adopted engine-observed instance whose listener's sequence restarts at 0 under the resumed run id, when it reports usage, then every event is inserted (no DuplicateReplay) and the totals count them.
ac6: Given a pre-v12 state dir with transitions, breaches, an outbox journal of N entries and an ack at k, when the engine opens, then resync_events, transition_events and budget_breach_events return the same records in the same order, export_events from k returns entries k+1..N with their seqs, the next event gets seq N+1, a breach recorded before the upgrade for a live instance's current run does not re-fire, and the journal is renamed outbox.jsonl.migrated.
ac7: Given a writer blocked on another process's write lock for more than 1 s, when a caller writes, then it gets StoreError::Busy within the bound and the write is not applied.
ac8: Given one message in a batch failing its guard, then only that caller gets the error and the other messages commit.
ac9: Given the bench at its gated seed, then the unacked batch flush is ≤ 250 ms, the single acked write p99 is ≤ 50 ms, and usage-commit-to-applied-pause is ≤ 1 s.
ac10: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py and test_automation.py pass; coverage ≥ 95%; AI-55 two-pass review done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-1-the-store-writer-and-run-scale-storage.md
