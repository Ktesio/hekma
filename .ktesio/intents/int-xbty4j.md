+++
id = "int-xbty4j"
kind = "intent"
title = "Scale substrate and the Run-scale benchmark: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-24-4-scale-substrate-and-the-run-scale-benchmark.md@Tasks & Acceptance (2)/#571cff1b"
+++

Part of: Scale substrate and the Run-scale benchmark

Acceptance checks:
ac13: Given a sentinel provider key and sentinel Run Key driven through proxied calls across a rotation and a drop, then the raw bytes of every remaining and dropped-then-recreated calls segment contain no sentinel (R1.2's scan extended to rotation and deletion), and the no-leak matrix (R1.15) still passes over per-call records.
ac14: Given the ladder at 10k and 100k in CI and 1M per O3's ruling, then at EVERY rung the first hekma ps exceptions page plus counts completes with p99 < 1 s strict (SM-8's number at 1M), the proxy's added p99 stays ≤ 10 ms with that rung's open-Run count in the snapshot, the publish and scaling gates hold, the healthy count reads index-only (EXPLAIN QUERY PLAN pinned), selector-filtered pages use the partial indexes, and the default no-flag perf report is byte-equivalent with the default ratchet against benches/baselines/perf-ubuntu-x86_64.json unchanged.
ac15: Given 1M seeded Runs with listings in flight, then supervision latency (the reaper tick and a bounded stop under load) stays within NFR-4's budgets — the listing reads hold no registry lock across page assembly (the pool), pinned by the contention arm; and the seeded owner rows mean the page assembles owner-row usage_rollup_instance reads (21-5 L7's gap closed).
ac16: Given a Run Key opening children through 8 levels of nesting, then the per-root-key cap refuses the open that would push the key's WHOLE open subtree past 1,000 with the typed breadth error, and the Operator remains uncapped.
ac17: Given the ladder's results, then docs/testing.md's Run-scale table records every rung (date, platform, seed, open count, page p99, publish p99, proxy p99, verdict) against NFR-4's two placeholder numbers, the build report maps them, and the PRD placeholder replacement is flagged for the owner's PRD edit after acceptance (this spec does not edit the PRD).
ac18: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py, and check_ad17_debt.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass covering the lock-model changes, the compaction's money-adjacent rollups and the snapshot path) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (line 66)
