+++
id = "int-hjdttf"
kind = "intent"
title = "Host-mode spec — the shim crate and the lock model (serve-shape measurement + bounded-options proposal)"
created = "2026-12-02"
supersedes = ["int-7dryf2"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-17-1-host-mode-spec-the-shim-crate-and-the-lock-model.md#0a9e0929"
+++

Problem: Epic 17 gates every later story on three unsettled decisions — the host crate's name, its HTTP stack (NFR-8 review), and the AD-18 lock-model outcome (reopen trigger (1) fired when AD-20 was ratified). AD-18 forbids assuming the outcome: the serve shape must be MEASURED against NFR-4, not argued.

Acceptance checks:
ac1: Given the no-flag invocation, when the harness runs, then its report and exit behavior are byte-equivalent to pre-17-1 and all seven existing gates behave identically.
ac2: Given --serve-shape, when the scenario completes, then it measured the serve shape through the PUBLIC async facade — concurrent reads + usage polling + one bounded stop + a subscribed reader — and every serve-gate verdict names measured vs budget against NFR-4.
ac3: Given a serve run over budget, when gates evaluate, then the run fails naming the metric and the evidence routes the AD-18 recommendation to the archived plan; given all budgets hold, then the recommendation is re-ratify-coarse citing the measured numbers.
ac4: Given the new pure math, when cargo test --workspace --all-targets runs, then the unit battery pins it and the example compiles — the wall-clock measurement stays out of ordinary test runs.
ac5: Given the CI perf-budgets job, when a PR runs, then the job is green with the existing canonical baseline (no unseeded coverage hard-fail) and scripts/test_automation.py's pins match the workflow.
ac6: Given the proposal doc, when Islam reads it, then every decision presents bounded options with stated trade-offs and exactly one recommendation — and no spine/PRD/epics/tracker edit preceded the pick.
ac7: Given Islam's pick, when the ratification-gated task runs, then the spine's AD-20 note, sprint-status, and docs record the outcome in one change.
ac8: Given handoff, when the house gates run, then cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace --all-targets, and python3 scripts/check_docs.py all pass.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-17-1-host-mode-spec-the-shim-crate-and-the-lock-model.md
