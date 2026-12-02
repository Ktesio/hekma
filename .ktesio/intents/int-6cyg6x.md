+++
id = "int-6cyg6x"
kind = "intent"
title = "Deferred: CI-runner serve-shape headroom watch"
created = "2026-12-02"
supersedes = ["int-b5vg53"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@CI-runner serve-shape headroom watch 9bcf538b#c05def28"
+++

source_spec: spec-17-1-host-mode-spec-the-shim-crate-and-the-lock-model.md summary: CI-runner serve-shape headroom watch — the run of record's tight budget (~1.03× CPU headroom at 1.94%/instance, effective 10) was measured on an 8-core local host; the blocking CI serve step runs on 2-4 vCPU shared runners where oversubscription shifts the process-wide aggregate math. evidence: docs/testing.md serve-shape measured record (2026-10-19 run + provenance note: heavier development loads measured 6.55-7.61%/instance); .github/workflows/ci.yml perf-budgets serve step. Trigger: the first red CI serve run — a maintainer call on the ×1.5 tolerance vs reader count, not a silent re-baseline.

Deferred from: sprint-change-proposal-2026-09-30-hosted-platform-readiness (correct-course, Batch; approved 2026-09-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
