+++
id = "int-mca2t2"
kind = "intent"
title = "Pin the budget dry run's ghost-run refusal through the per-Run Err arm"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/budget.rs"]
tags = ["coverage"]
+++

Problem: `plan_one` (crates/hekma/src/cli/budget.rs) plans one Run's
planned change through the engine's dry-run answer and matches on the answer:
an `Ok` outcome becomes the outcome row, a per-Run `Err` becomes a refusal
carrying the engine's own code and wording, and an absent answer is a
run-not-found refusal. The per-Run `Err` arm — a change planned against a Run
id the engine does not know — had no test of its own, so a refusal that lost
the engine's code or re-worded the message stayed green.

Acceptance checks:
ac1: `cargo test -p hekma --lib a_planned_change_on_a_ghost_run_is_refused_as_run_not_found` passes — a planned change against a ghost Run id is refused by `plan_one` as `run-not-found` with the engine's exact wording naming the Run, through the per-Run `Err` arm of the answer match.

Scope: tests only — crates/hekma/src/cli/budget.rs (mod tests). No production
change.
