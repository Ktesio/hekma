+++
id = "int-5bh5dz"
kind = "intent"
title = "Deferred: No perf-budgets --bypass scenario: the per-poll cost (≤ 5 ms at ≤ 64 tree processes) is not m..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-4-bypass-detecti...~2#0abb2b84"
+++

source_spec: spec-22-4-bypass-detection-in-the-shim.md (Verification: the cost gate) summary: No perf-budgets --bypass scenario: the per-poll cost (≤ 5 ms at ≤ 64 tree processes) is not measured in CI. evidence: crates/hekma-engine/src/backends/unix/bypass.rs. Trigger: a Host report of Shim CPU use, or the next perf-budgets pass.

Deferred from: From spec-22-4 (bypass detection in the Shim) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
