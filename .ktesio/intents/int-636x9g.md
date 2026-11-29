+++
id = "int-636x9g"
kind = "intent"
title = "3.3: Turn a $/1M rate into an enforced dollar cap"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-3-turn-a-1m-rate-into-an-enforced-dollar-cap.md#2080e0a9"
+++

As an Operator, I want to supply input/output Rates and set a Cost Cap, so that a runaway agent pauses before it surprises my bill. (FR-20, FR-21; SM-2)

Acceptance checks:
ac1: AC-A (verbatim — a Rate derives dollars; no retroactive repricing; a Rate change re-prices future only). Given a Rate supplied for an instance when usage accrues then the Usage Ledger derives dollars from metered tokens, historical dol... (line 24)
ac2: AC-B (verbatim — no Rate ⇒ dollar features inert and say so; token features work fully). Given no Rate supplied when I use dollar features then they are inert and say so, while token features work fully. Record the Decision precisely... (line 26)
ac3: AC-C (verbatim — the Breach Action executes in 100% of runs; latency ≤ metering interval + 1s). Given an integration test driving the mock agent past its Cost Cap when the cap is breached then the Breach Action executes in 100% of ru... (line 28)
ac4: Money is integer micro-dollars, NEVER f64 — the billing-correctness crux (AC-A, AC-C — AD-8; the 3-1 u64→i64 lesson). THE decisive representation decision of this story. Dollars MUST NOT be floating-point anywhere on the billing/en... (line 32)
ac5: The cost derivation is a pure function with an explicit rounding rule (AC-A — AD-8; exhaustively unit-tested). A PURE function (record the shape — RECOMMENDED fn cost_micros(input_tokens: u64, output_tokens: u64, rate: &Rate) -> Micr... (line 34)
ac6: The Rate is per-direction: separate input and output $/1M prices (AC-A — FR-20 [ASSUMPTION: split rates]). FR-20 + the PRD glossary say "input and output rates supported"; the 3-1 ledger ALREADY stores input_tokens and output_tokens se... (line 36)
ac7: The CostCap mirrors TokenBudget: per-run + cumulative DOLLAR ceilings (AC-C — FR-21 "per-run and cumulative scopes, same as FR-18"). A CostCap struct (record module domain::cost) carrying the two FR-21 scopes in MICRO-DOLLARS: per_run:... (line 38)
ac8: The dollar evaluator REUSES 3-2's BreachDecision/BreachScope/BreachAction/breach path — greenfield is only the cost math + CostCap (AC-C — AD-7; the story's efficiency crux). The enforcement DECISION machinery is DONE (3-2): BreachDe... (line 40)
ac9: EstimateLabel + exactly ONE currency-rendering module (AC-A, AC-B — AD-8, THE governing decision for 3-3's honesty; grep-lint-enforced). AD-8 (verbatim): "exactly one rendering module owns currency formatting; its input type requires a... (line 42)
ac10: The breach event + Fleet cost view carry dollars + EstimateLabel, extending 3-2's frozen shapes (AC-C, AC-B — AD-14, FR-22/FR-23). 3-2 froze BudgetBreachEvent (tokens only — event.rs, asserting no dollars at :475) and the Fleet Budge... (line 44)
ac11: The Rate + Cost-Cap values are read through the Epic-2 config system (AC-A, AC-B, AC-C — AD-9). The Rate (per-direction) + the CostCap scopes are per-instance config values resolved through the Epic-2 EffectiveConfig (domain/config.rs)... (line 46)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-3-turn-a-1m-rate-into-an-enforced-dollar-cap.md
