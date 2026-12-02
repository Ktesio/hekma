+++
id = "int-c1szt6"
kind = "intent"
title = "Pin the budget dry run's per-Run Err arm: the engine's refusal passes through, a ghost id reads run-not-found"
created = "2026-12-02"
supersedes = ["int-mca2t2"]
paths = ["crates/hekma/src/cli/budget.rs"]
tags = ["coverage"]
+++

Problem: `plan_one` (crates/hekma/src/cli/budget.rs) plans one Run's
change through the engine's dry-run answer and matches on it: an `Ok`
outcome becomes the outcome row, a per-Run `Err` becomes a refusal carrying
the engine's own code and wording (the Some(Err) arm), and an absent answer
is a run-not-found refusal built by hand (the None arm). A pin on a ghost id
cannot tell the arms apart — the engine's NotFound and the None fallback
produce the same code and message — so a change that dropped the engine's
error in the Some(Err) arm, turning every per-Run refusal into run-not-found,
stayed green. Restates int-mca2t2.

Acceptance checks:
ac1: `cargo test -p hekma --lib a_planned_change_on_a_ghost_run_is_refused_as_run_not_found` passes — a planned change against a ghost Run id is refused as `run-not-found` naming the Run (the outcome; either arm answers it).
ac2: `cargo test -p hekma --lib a_planned_change_on_an_ended_run_keeps_the_engines_refusal` passes — a change planned on an ended Run comes back as the engine's own `run-ended` code and exact wording, a refusal the None fallback cannot build, through the Some(Err) arm.

Scope: tests only — crates/hekma/src/cli/budget.rs (mod tests). No production
change.
