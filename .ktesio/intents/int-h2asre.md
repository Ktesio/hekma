+++
id = "int-h2asre"
kind = "intent"
title = "Deferred: Between a planned relaunch being dropped (its engine exited during the backoff) and the next engi..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-2-runs-as-first-...~5#5c12338e"
+++

source_spec: spec-21-2-runs-as-first-class-entities.md (AI-55 adversarial review, finding 2) summary: Between a planned relaunch being dropped (its engine exited during the backoff) and the next engine open, the Run reads active with the failed Anomaly; the open's sweep then ends it (relaunch-not-run). A concurrently running host that does execute the relaunch reopens it, so the Run can read ended briefly before it runs again. evidence: domain/runs/ops.rs (end_runs_without_a_process, the reopen in ensure_supervised), called from adopt_orphans. Trigger: story 21.4 (one data-path owner execut...

Deferred from: Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
