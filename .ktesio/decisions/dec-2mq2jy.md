+++
id = "dec-2mq2jy"
kind = "decision"
title = "Architecture: AD-7 — One metering/enforcement pipeline"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-7 — One metering/enforcement pipe...#74718876"
+++

- **Binds:** FR-18..23, SM-2
- **Prevents:** budget checks scattered across call sites, each with its own race against the ledger.
- **Rule:** `MeteringSource` → UsageEvent → ledger transaction → `BudgetEvaluator` (inside the same commit path) → BreachDecision → the supervisor (process actions) or the published disposition snapshot (wire actions, AD-26) executes the Breach Action — default **`warn`** since 2026-10-30 (was `pause`) — and the breach event is emitted. No other code path may mutate the Usage Ledger or trigger Breach Actions. A **Run** is the PRD Glossary Run (AD-25): for a supervised Agent Instance, the span from an operator `start` to the next operator `stop` or terminal failure, *including* Restart Policy relaunches; "per-run" budget scope means exactly that Run. Every UsageEvent carries at minimum {run id, instance id when supervised, input, output, cached tokens, metering source, per-call id when from the proxy, timestamp}. The `engine-observed` source is the shared Metering Proxy (AD-26), which replaces the per-instance loopback listener. `[ASSUMPTION: OpenAI-compatible usage JSON covers the v1 targets; other provider schemas are Deferred.]`
- **Breach default and upgrade (2026-10-30, PRD FR-21):** the default Breach Action has exactly one source, the **default Policy** (AD-25); no config layer carries a default `budget.breach_action`, and the code's `#[default]` is used only to seed that Policy. On the first open after the upgrade (a state.db migration step), every instance whose *instance* and *kind* layers carry no `budget.breach_action` gets `pause` written at the instance layer, plus a store marker (not a config key). The marker renders the "kept on pause by upgrade" note in the Fleet listing and on the instance's Runs until the k...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
