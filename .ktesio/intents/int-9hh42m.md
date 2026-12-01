+++
id = "int-9hh42m"
kind = "intent"
title = "Scale substrate and the Run-scale benchmark"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-4-scale-substrate-and-the-run-scale-benchmark.md#a182eb8e"
+++

Problem: Hekma claims every surface holds at a million Runs, and NFR-4's amendment says the placeholders are replaced "after the Epic 24 benchmark" — but the substrate cannot hold that load today. Every snapshot publish clones the whole RunSnapshot (RunSnapshot::with calls self.clone()), so at 1M open Runs each writer batch pays ~1M map copies on its ack path. Ended Runs never leave state.db: their rows, labels and latches accumulate forever, and 21-5's listing window is a read-side filter that hides rows without removing them — explicitly a lie until compaction exists. The calls store ...

Acceptance checks:
ac1: Given Engine::agent_home called while another command holds the registry lock for a bounded 5 s stop, then agent_home returns immediately with no lock taken (pure path arithmetic, the doc comment now pinned by a test); given read_agent_l... (line 54)
ac2: Given the adversarial 25-instance fixture (24 healthy, one pathological with an armed Stop budget, a --follow reader loop), then the per-site TimedMutex histogram reports max and p99 hold for every instrumented site, fleet() and instance... (line 55)
ac3: Given engine.rs after Step 2, then it contains no bare .lock() outside a named critical() / cell_scope() scope, &mut Supervisor is unreachable without a held registry-guard closure (compiler-enforced), scripts/check_ad17_debt.py validate... (line 56)
ac4: Given Step 3's splits, then Registry::remove's recursive Agent Home deletion runs OFF the gate (a wedged filesystem delete no longer holds the store gate — pinned by the histogram at the remove_row/delete_home seam), the 81-style call ... (line 57)
ac5: Given Step 4's SupervisorShared + InstanceState split, then every supervisor method takes (&SupervisorShared, &StoreGate, &mut InstanceState), the ONE global supervisor mutex is unchanged (no cell, no per-instance lock — Step 5 is not ... (line 58)
ac6: Given 1,000,000 open Runs in the snapshot and a writer batch that changes 8 of them, then the publish allocates only for the 8 changed entries (no whole-map clone — pinned by an allocation-count test), completes with p99 ≤ 10 ms, and... (line 59)
ac7: Given a snapshot reader (the proxy's per-call read, Engine::authenticate, the SSE filter), then it still takes ONE lock-free Arc clone and its lookups resolve newest-delta-first then base with identical results; given 100k Runs ended sin... (line 60)
ac8: Given a second engine committing a revocation on the same state dir, then the proxy-owning engine's data_version reload republishes a fresh base within 1 s (23-1's bound kept) and the O(changed) publish does not regress it (the reload is... (line 61)
ac9: Given a Run that ended 8 days ago (window 7) with no open descendants, then after the sweeper's pass it exists ONLY as a compacted_runs row carrying its run id, usage totals (input/output/cached tokens and dollars), labels with sources, ... (line 62)
ac10: Given a Run that ended 8 days ago but still has an open child, then it is NOT compacted (eligible again once its last descendant ends); given a Run that ended 2 days ago, then it is not compacted and hekma ps --all shows full detail exac... (line 63)
ac11: Given hekma run show <compacted id>, then the answer is the compacted summary naming what was kept and that detail was compacted (never a silent not-found); given hekma run retention --runs 30, then both the listing cutoff and the compac... (line 64)
ac12: Given the calls store with segments from the last 10 days and a 7-day calls window, then the writer writes only today's head segment (the oldest-segment drift is gone), a call's start and close records land in the same segment, every ret... (line 65)
ac13: Given a sentinel provider key and sentinel Run Key driven through proxied calls across a rotation and a drop, then the raw bytes of every remaining and dropped-then-recreated calls segment contain no sentinel (R1.2's scan extended to rot... (line 66)
ac14: Given the ladder at 10k and 100k in CI and 1M per O3's ruling, then at EVERY rung the first hekma ps exceptions page plus counts completes with p99 < 1 s strict (SM-8's number at 1M), the proxy's added p99 stays ≤ 10 ms with that rung'... (line 67)
ac15: Given 1M seeded Runs with listings in flight, then supervision latency (the reaper tick and a bounded stop under load) stays within NFR-4's budgets — the listing reads hold no registry lock across page assembly (the pool), pinned by th... (line 68)
ac16: Given a Run Key opening children through 8 levels of nesting, then the per-root-key cap refuses the open that would push the key's WHOLE open subtree past 1,000 with the typed breadth error, and the Operator remains uncapped.
ac17: Given the ladder's results, then docs/testing.md's Run-scale table records every rung (date, platform, seed, open count, page p99, publish p99, proxy p99, verdict) against NFR-4's two placeholder numbers, the build report maps them, and ... (line 70)
ac18: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py, and check_ad17_debt.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass cover... (line 71)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-4-scale-substrate-and-the-run-scale-benchmark.md
