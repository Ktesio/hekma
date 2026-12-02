+++
id = "int-snfhhy"
kind = "intent"
title = "Deferred: Between a planned relaunch being dropped (its engine exited during the backoff) and the next engi..."
created = "2026-12-02"
supersedes = ["int-h2asre"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Between a planned relaunch being dropped ... 12b02cff#5b267130"
+++

source_spec: spec-21-2-runs-as-first-class-entities.md (AI-55 adversarial review, finding 2) summary: Between a planned relaunch being dropped (its engine exited during the backoff) and the next engine open, the Run reads active with the failed Anomaly; the open's sweep then ends it (relaunch-not-run). A concurrently running host that does execute the relaunch reopens it, so the Run can read ended briefly before it runs again. evidence: domain/runs/ops.rs (end_runs_without_a_process, the reopen in ensure_supervised), called from adopt_orphans. Trigger: story 21.4 (one data-path owner executes every plan) — the window closes.

Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
