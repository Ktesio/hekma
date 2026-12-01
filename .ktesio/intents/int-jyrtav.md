+++
id = "int-jyrtav"
kind = "intent"
title = "Deferred: The listing's selector arms still build the match set twice, listing reads still assemble under t..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-4-scale-substrat...#6e29f9c1"
+++

source_spec: spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (Phase 3 leftovers) summary: The listing's selector arms still build the match set twice, listing reads still assemble under the registry mutex (no reader pool), and the ladder does not compose the proxy scenario (run_scale_proxy_p99_le_10ms). The ladder, the covering count index and the two scale fixes it found landed in phase 3. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (listing_arms), crates/hekma-engine/src/domain/registry.rs (list_runs). Trigger: phase 4, with AD-18 Steps 0–4.

Deferred from: From spec-24-4 (scale substrate) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
