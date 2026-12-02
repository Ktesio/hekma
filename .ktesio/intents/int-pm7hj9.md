+++
id = "int-pm7hj9"
kind = "intent"
title = "Deferred: NFR-4's 1M-Run rung is dated: the only row is a 2026-11-14 laptop run on pre-merge code"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: epic-24-retro-2026-12-01...~2#4710f38a"
+++

source_spec: epic-24-retro-2026-12-01.md (F9) summary: NFR-4's 1M-Run rung is dated: the only row is a 2026-11-14 laptop run on pre-merge code. CI runs the ladder at 100k. The proxy ≤10 ms p99 scenario is measured at 1,000 Runs only and is not composed with --run-scale. evidence: docs/testing.md (the Run-scale table), crates/hekma-engine/examples/perf-budgets.rs (--run-scale, --proxy). Trigger: AI-92, or a release that quotes NFR-4.

Deferred from: From the Epic 19, 22, 23 and 24 retrospectives (closeout, 2026-12-01)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
