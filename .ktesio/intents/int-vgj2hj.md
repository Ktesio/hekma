+++
id = "int-vgj2hj"
kind = "intent"
title = "Deferred: The --ps-seed gate binds at the CI seed (10k) with the once-retry policy"
created = "2026-12-01"
supersedes = ["int-3vw3mk"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-5-hekma-ps.md (D...~2#6a8c09d2"
+++

source_spec: spec-21-5-hekma-ps.md (Design Notes: the bench mode) summary: The --ps-seed gate binds at the CI seed (10k) with the once-retry policy; the 10k/100k/1M ladder and a proxy p99 stay the scale substrate story's (24.4), which owns the proxy and the compaction work the ladder exercises. A local 100k number is recorded in docs/testing.md's measured table (30.06 ms p99, 2026-11-12). evidence: crates/hekma-engine/examples/perf-budgets.rs (run_ps_scenario, PS_GATED_METRICS); docs/testing.md. Trigger: story 24.4. resolved-in-part by story 24-4 (2026-12-01): the 10k/100k/1M ladder landed ...

Deferred from: Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
