+++
id = "int-3rxyk1"
kind = "intent"
title = "Policies, the default Policy and the warn default"
created = "2026-12-01"
supersedes = ["int-2j93hj"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-3-policies.md#d9e6568b"
+++

Problem: Budgets are per-instance config keys and nothing more. An Operator cannot set one ceiling for every Run a label names, cannot give wire Runs a Rate source, and the implicit Breach Action default — pause since story 3-2 — freezes a looping agent mid-task the Operator never opted into stopping (NFR-9's spirit; the 2026-10-30 FR-21 amendment). The default lives in code (BreachAction::default() via .unwrap_or_default() in resolve_token_budget/resolve_cost), so no surface can show or change it, and 21-9's labels_changed hook is a no-op with nothing to re-resolve.

Acceptance checks:
ac1: Given a fresh state dir, when the engine opens, then user_version is 15, exactly one default Policy exists (no ceilings, action warn, scent off, an empty Rate table), and no config layer carries budget.breach_action; a newly registered i... (line 45)
ac2: Given a v14 state dir with instances A (no budget.breach_action anywhere), B (explicit stop at the instance layer) and C (a kind-default layer carrying warn — pinned through the kind-default seam), when the engine opens, then A's insta... (line 46)
ac3: Given the upgrade interrupted at each stage — (a) after the state.db transaction, before any config.toml write; (b) between config.toml writes; (c) after the writes, before the closing transaction — when the engine reopens, then it r... (line 47)
ac4: Given a hand-edited config.toml with breach_action = "throttle", when limits resolve, then the action is pause (fail closed) and a diagnostic names the value and layer — never the new warn default.
ac5: Given Policies P1 team=core (tokens per-run 1M, action pause) and P2 team=core,env=prod (tokens per-run 2M, action warn) and a Run bound team=core,env=prod, then P2's Selector is the strict superset, so the per-run token ceiling is 2M fr... (line 49)
ac6: Given a Run whose Caller label team=core matches a Policy's Selector, the Policy does NOT apply (bound labels only); a bound team=core on the same Run makes it apply.
ac7: Given a Policy with action pause matched by a child Run at depth announced, then the child's effective action is warn, it carries the depth-fallback Anomaly naming the depth and the Policy, and hekma policy create|change reported the fal... (line 51)
ac8: Given a Policy Cost Cap and an instance whose model is absent from the Rate table with no other Rate source, then the Run carries the unpriced-model Anomaly naming the model and the Policy, and the Anomaly clears when a Rate resolves (a ... (line 52)
ac9: Given an open Run under a matched Policy, when the Operator lowers the Policy's per-run token ceiling below the Run's usage, then the breach records in that writer batch (breach row, latch, outbox, breach Anomaly, process action applied ... (line 53)
ac10: Given a block-action Policy breach that raised a fence with TWO latched reasons (tokens per-run and dollars cumulative), when the Operator raises only the token ceiling above the totals, then the token reason clears, the dollars reason h... (line 54)
ac11: Given a bound-label change from any 21-9 path (verb, config write, relaunch, adoption) and a Run creation, then the Run's Policies re-resolve in the same writer job and the published snapshot entry carries the resolution (pinned by a tes... (line 55)
ac12: Given hekma policy list|show (--json), create/change/delete with --dry-run, then reads never start a host, writes route through the local Service Host, the dry run reports the matched set and fallback count without writing, and the exit ... (line 56)
ac13: Given GET /v0/policies and GET/POST/PATCH/DELETE /v0/policies/{name} with the operator bearer, then CRUD answers 200/201/204, create/change answers include matched and fallbacks, a duplicate name is 409 policy-exists, default cannot be d... (line 57)
ac14: Given the governance vectors, then a policy case kind pins the resolution rules above, vectors_version is 1.3.0, every 1.2.0 case is byte-identical, and the verifier passes.
ac15: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; AI-55 two-pass review done (money code).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-3-policies.md
