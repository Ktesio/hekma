+++
id = "int-9c12x5"
kind = "intent"
title = "Deferred: Trend tracking against prior runs (baseline-file comparison)"
created = "2026-12-08"
links = ["touches:int-hhdm0b"]
supersedes = ["int-e4qfd4"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Trend tracking against prior runs (baseli... 8fa932f2#3cb0d435"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-5-benchmark-the-performance-budgets.md summary: Trend tracking against prior runs (baseline-file comparison) — the perf harness prints one self-contained, gated report per run but nothing compares runs over time (e.g. a committed baseline JSON the harness diffs against, with a bounded regression delta and a documented update procedure). evidence: Each run's record is preserved (the CI perf-budgets job log + the uploaded JSON artifact, and local stdout), so the raw material exists; but detecting a slow multi-week drift (e.g. reads creeping from 6 ms toward 100 ms) is manual. A baseline file adds storage + churn questions (which platform's baseline is canonical; how updates are ratified) that deserve a focused change rather than riding this story's gate work. resolved: story 15-5 (2026-10-17) — --baseline/--write-baseline + the additive ×1.15 ratchet over every gated metric (improvements free; exactly-at-limit within; non-positive baselines surface no-ratchet and keep their absolute gate; gating CI mode only — the canonical baseline's own leg — other platforms report-only), the ONE committed canonical baseline benches/baselines/perf-ubuntu-x86_64.json updated by PR (the visible diff IS the ratification; procedure + provenance note in docs/testing.md), ratchet math and baseline error arms pinned by the example's gate-math tests.

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
