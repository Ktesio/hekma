+++
id = "int-zyeem9"
kind = "intent"
title = "Perf-budgets baseline trend tracking (committed baseline, ratchet deltas, documented updates)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-15-5-perf-baseline-trend-tracking.md#895adfbb"
+++

Problem: The perf-budgets harness (crates/hekma-engine/examples/perf-budgets.rs) prints one self-contained gated JSON report per run, but nothing compares runs over time — a slow multi-week drift (reads creeping from 6 ms toward 100 ms) is invisible until it crosses the absolute budget (Fibery 175, the 7-5 deferred finding: "a baseline file adds storage + churn questions (which platform's baseline is canonical; how updates are ratified) that deserve a focused change").

Acceptance checks:
ac1: Given a baseline and a current report where every gated metric is within 1.15×, then the ratchet passes and the trend block names each delta.
ac2: Given any gated metric beyond 1.15× on a gate platform, then the run fails non-zero with baseline/current/delta/tolerance in the verdict.
ac3: Given a local non-gate platform run with --baseline, then the trend reports but nothing gates.
ac4: Given no flags, then the report is byte-equivalent to today's.
ac5: Given a missing/corrupt/schema-mismatched baseline file, then a loud named error, non-zero exit, never a silent no-trend run.
ac6: Gates: fmt/clippy/workspace tests/check_docs green; the in-file ratchet unit tests green.

Status: implemented
Full text: _bmad-output/implementation-artifacts/spec-15-5-perf-baseline-trend-tracking.md
