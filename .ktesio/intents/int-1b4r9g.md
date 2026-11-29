+++
id = "int-1b4r9g"
kind = "intent"
title = "3.2: Enforce token budgets at the runner level"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-2-enforce-token-budgets-at-the-runner-level.md#7264da16"
+++

As an Operator, I want per-run and cumulative Token Budgets whose breach triggers the configured Breach Action, so that token consumption is bounded even when I'm not watching. (FR-18, FR-21 pipeline)

Acceptance checks:
ac1: AC-A (verbatim — budget breach drives the Breach Action inside the commit path; a breach event is always recorded). Given a Token Budget set on a running instance when metered consumption reaches the budget then the BudgetEvaluator (in... (line 24)
ac2: AC-B (verbatim — budgets are inspectable and changeable while running, applying immediately). And budgets are inspectable and changeable while running, applying immediately. The budget is a per-instance CONFIG value read through the Ep... (line 26)
ac3: AC-C (verbatim — the Breach Action is per-instance configurable among pause/stop/warn). And the Breach Action is per-instance configurable among pause/stop/warn. The Breach Action is a per-instance CONFIG value (same Epic-2 config surf... (line 28)
ac4: The TokenBudget domain type is per-run + cumulative token ceilings, and NOTHING more (AC-A, AC-B — AD-7/FR-18). A TokenBudget struct in the engine domain (record the module — RECOMMENDED domain::budget, sibling to domain::usage) carr... (line 32)
ac5: The BudgetEvaluator — pure token math, invoked inside the commit path (AC-A — AD-7 the governing seam). Introduce a BudgetEvaluator (record the shape — RECOMMENDED a pure function / small struct BudgetEvaluator::evaluate(totals_run... (line 34)
ac6: The Breach Action executes via Epic 1's existing lifecycle — NO new state, NO new transition edge (AC-A, AC-C — AD-15). The supervisor executes a Breached decision by calling the EXISTING lifecycle ops: pause → Supervisor::pause, s... (line 36)
ac7: A breach event is ALWAYS recorded, regardless of action (AC-A — AD-14, AD-12; FR-21 "breaches are always recorded as events regardless of action"). Every Breached decision records a breach event even when the action is warn (no lifecyc... (line 38)
ac8: The budget + Breach-Action values are read through the Epic-2 config system (AC-B, AC-C — AD-9). The TokenBudget scopes and the BreachAction are per-instance config values resolved through the Epic-2 EffectiveConfig (crates/ktesio-engi... (line 40)
ac9: budget in Fleet detail becomes real for TOKENS; the 3-1 None seed is retired for the token half (AC-A, AC-C — FR-4/FR-22). FleetEntry.budget is None today (the honest 3-1 seed — crates/ktesio-engine/src/domain/fleet.rs:119). 3-2 make... (line 42)
ac10: The breach event rides the AD-14 event schema (AC-A, AC7 — AD-14, forward seam for FR-33/FR-21 event). AD-14 lists "breaches" explicitly among the versioned event structs the subscription API + kt --json share (AD-14 binds FR-21). 3-2 ... (line 44)
ac11: Output discipline + honest scoping notes (AD-12, NFR-5, NFR-7 — the forward-reference hygiene). The budget/status + remaining tokens + the Breach Action ride STDOUT (the kt agent list/show table / the --json document); a warn-action br... (line 46)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-2-enforce-token-budgets-at-the-runner-level.md
