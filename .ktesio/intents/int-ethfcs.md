+++
id = "int-ethfcs"
kind = "intent"
title = "3.2: Enforce token budgets at the runner level"
created = "2026-12-01"
supersedes = ["int-1b4r9g"]
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-2-enforce-token-budgets-at-the-runner-level.md#b452a367"
+++

As an Operator, I want per-run and cumulative Token Budgets whose breach triggers the configured Breach Action, so that token consumption is bounded even when I'm not watching. (FR-18, FR-21 pipeline)

Acceptance checks:
ac1: AC-A (verbatim — budget breach drives the Breach Action inside the commit path; a breach event is always recorded). Given a Token Budget set on a running instance when metered consumption reaches the budget then the BudgetEvaluator (in... (line 24)
ac2: AC-B (verbatim — budgets are inspectable and changeable while running, applying immediately). And budgets are inspectable and changeable while running, applying immediately. The budget is a per-instance CONFIG value read through the Ep... (line 26)
ac3: AC-C (verbatim — the Breach Action is per-instance configurable among pause/stop/warn). And the Breach Action is per-instance configurable among pause/stop/warn. The Breach Action is a per-instance CONFIG value (same Epic-2 config surf... (line 28)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-2-enforce-token-budgets-at-the-runner-level.md
