+++
id = "int-hhdm0b"
kind = "intent"
title = "Benchmark the performance budgets"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-7-5-benchmark-the-performance-budgets.md#81d90fc3"
+++

Problem: NFR-4's budgets (read commands <1s on a 25-instance Fleet; supervision overhead ≤2% CPU and ≤50MB RSS per running instance) are PRD placeholders marked "for architecture to validate" — nothing measures them, so they are asserted, not real (the story's own words).

Acceptance checks:
ac1: Given the perf job, when it runs on a 25-instance fleet, then read latency, CPU-per-instance, and RSS-per-instance are MEASURED (printed) and gated per the documented policy.
ac2: Given a regression (reads over budget or RSS over budget), when the perf job runs, then it fails.
ac3: Given the harness locally, when run, then the strict budgets gate without CI tolerance.
ac4: Given the workspace battery, then everything passes and the perf harness is excluded from ordinary test runs (explicit gating, not #[ignore] sprawl).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-7-5-benchmark-the-performance-budgets.md
