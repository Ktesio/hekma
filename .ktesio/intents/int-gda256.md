+++
id = "int-gda256"
kind = "intent"
title = "Deferred: The --ps-seed gate binds at the CI seed (10k) with the once-retry policy"
created = "2026-12-03"
supersedes = ["int-vgj2hj"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The --ps-seed gate binds at the CI seed (... 25469e57#a768a7e5"
+++

source_spec: spec-21-5-hekma-ps.md (Design Notes: the bench mode) summary: The --ps-seed gate binds at the CI seed (10k) with the once-retry policy; the 10k/100k/1M ladder and a proxy p99 stay the scale substrate story's (24.4), which owns the proxy and the compaction work the ladder exercises. A local 100k number is recorded in docs/testing.md's measured table (30.06 ms p99, 2026-11-12). evidence: crates/hekma-engine/examples/perf-budgets.rs (run_ps_scenario, PS_GATED_METRICS); docs/testing.md. Trigger: story 24.4. resolved-in-part by story 24-4 (2026-12-01): the 10k/100k/1M ladder landed as perf-budgets --run-scale (run_run_scale_scenario, CI at 100k, the 1M row in docs/testing.md); the proxy composition (run_scale_proxy_p99_le_10ms) is not built. Trigger: the proxy p99 at each rung.

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
