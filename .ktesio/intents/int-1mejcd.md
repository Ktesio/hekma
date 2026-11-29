+++
id = "int-1mejcd"
kind = "intent"
title = "Story 3.2: Enforce token budgets at the runner level"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want per-run and cumulative Token Budgets whose breach triggers the configured Breach Action, So that token consumption is bounded even when I'm not watching. (FR-18, FR-21 pipeline)

Part of Epic 3: Bound Tokens and Dollars (Cost Governance).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a Token Budget set on a running instance **When** metered consumption reaches the budget **Then** the BudgetEvaluator (inside the ledger commit path, AD-7) emits a BreachDecision and the supervisor executes the Breach Action — default `pause` (ratified) — within one metering interval, and a breach event is always recorded regardless of action **And** budgets are inspectable and changeable while `running`, applying immediately **And** the Breach Action is per-instance configurable among pause/stop/warn (line 497)

Status: done
Story file: _bmad-output/implementation-artifacts/3-2-enforce-token-budgets-at-the-runner-level.md
Full text: _bmad-output/planning-artifacts/epics.md (line 489)
