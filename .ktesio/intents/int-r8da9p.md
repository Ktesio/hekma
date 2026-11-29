+++
id = "int-r8da9p"
kind = "intent"
title = "6.3: Govern and interact with Hermes end-to-end (UJ-1 for real)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real.md#e05c6807"
+++

Problem: Story 6.2 proved the hermes adapter launches end-to-end, but UJ-1's governance journey — ledger metering with replay idempotency, budget/cost-cap enforcement with breach→pause, honest usage reporting, both memory kinds, interaction — was never composed against a real (native-adapter) agent. Two seams on a BestEffort-pause adapter have zero committed proof: budget-breach pause, and --kind native memory attach.

Acceptance checks:
ac1: Given a shimmed hermes emitting a replayed batch, when reconciled, then committed rows equal the batch exactly (no double-count) and fleet totals match.
ac2: Given a hermes (BestEffort-pause) instance crosses a token budget or dollar cap, then it commits paused with exactly one BudgetExceeded breach citing the honest metering source.
ac3: Given a hermes instance with native backing, when started, then no HERMES_HOME is injected and no directory is created.
ac4: Given the UJ-1 journey via documented kt commands, then tokens + estimated dollars appear only with honest labels and interaction works on the governed instance.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real.md
