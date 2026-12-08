+++
id = "int-3f1da3"
kind = "intent"
title = "Deferred: Seven lows from the second review pass, six latent until a Caller credential exists: N1 the resol..."
created = "2026-12-08"
supersedes = ["int-b47f6q"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Seven lows from the second review pass, s... 0ca54e56#f21a061c"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (independent review round 2 — READY with follow-ups) summary: Seven lows from the second review pass, six latent until a Caller credential exists: N1 the resolver compares a Caller action with the pre-depth-fallback action while the authority check uses the post-fallback one (a Caller pause over a fallen-back Policy block commits and has no effect); N2 a Caller tightening an unpriced Policy dollar cap clears unpriced-model; N3 the limits-changed event and the snapshot don't name the Caller layer; N4 a child-open write's action row is re-attributed to the next writer; N5 a Caller cannot clear its own dormant row; N6 the run-<d>-<d> agent-name fix is not carried to budget and label; N7 no governance vector covers the Caller layer. Nits: budget show fails a page when a listed Run disappears mid-read; a committed verb's failed Fleet read-back is dropped silently. evidence: the review report (orchestrator scratchpad, adversarial-review-2.md); domain/runs/policy.rs (the Caller layer), domain/runs/limits.rs (the authority check), domain/runs/ops.rs, crates/hekma/src/cli/. Trigger: story 22.1 (handed to its build, which issues the first Caller credential). resolved: story 22-1 (2026-11-12, ktesio/22-1-run-keys) — N1-N7 folded in with a mutation-checked test each (registry_limits_tests.rs n1_…n5_, fanout_cli.rs an_agent_named_like_a_legacy_run_id_is_still_the_agent, the six policy-caller-* governance cases); the Operator clear now reaches the Caller layer; L2 taken conservatively (see the L2 entry above).

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
