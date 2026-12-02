+++
id = "int-b32rdj"
kind = "intent"
title = "Deferred: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (..."
created = "2026-12-02"
supersedes = ["int-3bb6b9"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The 21-1 writer bench's AFTER numbers on ... 9cf5c715#de5ed1b2"
+++

source_spec: spec-21-3-policies.md (Verification — the bench) summary: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (two runs: 6,583/s and 6,704/s on one build, ±2% noise), acked write p99 257 µs, usage-commit-to-decision 1.39 ms — inside 21-1's gates (batch ≤250 ms, acked p99 ≤50 ms, commit-to-action ≤1 s). The BEFORE side (the merge-base build) was not rebuilt in this session to keep the in-flight suite's target dir stable; the per-event path added one Arc clone and the pure resolve over a one-Policy set beside the existing config read, and the two same-build runs' spread already brackets the expected delta. evidence: registry_policy.rs (PolicyCache, resolved_limits); store/writer/tests.rs::writer_bench_default_seed runs of 2026-11-10. Trigger: story 24.4's scale benchmark, or the independent review demanding the base-build number.

Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
