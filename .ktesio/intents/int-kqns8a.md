+++
id = "int-kqns8a"
kind = "intent"
title = "Deferred: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (..."
created = "2026-12-03"
supersedes = ["int-b32rdj"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The 21-1 writer bench's AFTER numbers on ... 9cf5c715#706ebd28"
+++

source_spec: spec-21-3-policies.md (Verification — the bench) summary: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (two runs: 6,583/s and 6,704/s on one build, ±2% noise), acked write p99 257 µs, usage-commit-to-decision 1.39 ms — inside 21-1's gates (batch ≤250 ms, acked p99 ≤50 ms, commit-to-action ≤1 s). The BEFORE side (the merge-base build) was not rebuilt in this session to keep the in-flight suite's target dir stable; the per-event path added one Arc clone and the pure resolve over a one-Policy set beside the existing config read, and the two same-build runs' spread already brackets the expected delta. evidence: registry_policy.rs (PolicyCache, resolved_limits); store/writer/tests.rs::writer_bench_default_seed runs of 2026-11-10. Trigger: story 24.4's scale benchmark, or the independent review demanding the base-build number. resolved-in-part by story 24-4 (2026-12-01): perf-budgets --run-scale now gates the acked-write p99 at 10k, 100k and 1M Runs (run_scale_acked_write_p99_le_50ms, docs/testing.md ladder table: 6.0 ms at 100k, 34.5 ms at 1M); the merge-base BEFORE number for 21-3's per-event path was still never measured. Trigger: a reviewer demanding the base-build number.

Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
