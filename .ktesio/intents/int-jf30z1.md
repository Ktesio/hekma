+++
id = "int-jf30z1"
kind = "intent"
title = "Policies, the default Policy and the warn default: Tasks & Acceptance"
created = "2026-12-03"
supersedes = ["int-dpevp6"]
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-21-3-policies.md@Tasks & Acceptance/#bd40b5da"
+++

Part of: Policies, the default Policy and the warn default

Acceptance checks:
ac1: Given a fresh state dir, when the engine opens, then user_version is 15, exactly one default Policy exists (no ceilings, action warn, scent off, an empty Rate table), and no config layer carries budget.breach_action; a newly registered instance with no explicit action and no matching Policy resolves action warn, and its registration response names warn.
ac2: Given a v14 state dir with instances A (no budget.breach_action anywhere), B (explicit stop at the instance layer) and C (a kind-default layer carrying warn — pinned through the kind-default seam), when the engine opens, then A's instance layer gains budget.breach_action = "pause" written explicitly, B and C are untouched (C resolves its kind layer's warn), A carries the "kept on pause by upgrade" note in the Fleet listing and on its Runs (human and --json), exactly one breach_default_upgraded event is on the bus and in the outbox listing A, and a breach on A still pauses.
ac3: Given the upgrade interrupted at each stage — (a) after the state.db transaction, before any config.toml write; (b) between config.toml writes; (c) after the writes, before the closing transaction — when the engine reopens, then it resumes from the pending list, no instance ever resolves warn through the gap (pending and marker rows resolve pause), the config.toml writes are idempotent, and the event fires exactly once across all attempts; an instance whose config.toml is missing or unwritable keeps pause through its marker with a diagnostic.
ac4: Given a hand-edited config.toml with breach_action = "throttle", when limits resolve, then the action is pause (fail closed) and a diagnostic names the value and layer — never the new warn default.
ac5: Given Policies P1 team=core (tokens per-run 1M, action pause) and P2 team=core,env=prod (tokens per-run 2M, action warn) and a Run bound team=core,env=prod, then P2's Selector is the strict superset, so the per-run token ceiling is 2M from P2 — the most specific Selector wins per limit, whatever the value; given two Policies with incomparable Selectors (neither a term-set superset, e.g. a=1,b=2 vs a=1,c=3) both setting the action (pause vs warn), the tie resolves to pause (the tightest), and a ceiling tie resolves to the lower value; an explicit limit on the Run or the instance outranks both.
ac6: Given a Run whose Caller label team=core matches a Policy's Selector, the Policy does NOT apply (bound labels only); a bound team=core on the same Run makes it apply.
ac7: Given a Policy with action pause matched by a child Run at depth announced, then the child's effective action is warn, it carries the depth-fallback Anomaly naming the depth and the Policy, and hekma policy create|change reported the fallback count before writing; when the Run's depth later supports the action, the Anomaly clears and the action takes effect.
ac8: Given a Policy Cost Cap and an instance whose model is absent from the Rate table with no other Rate source, then the Run carries the unpriced-model Anomaly naming the model and the Policy, and the Anomaly clears when a Rate resolves (a table entry added, an instance Rate set).
ac9: Given an open Run under a matched Policy, when the Operator lowers the Policy's per-run token ceiling below the Run's usage, then the breach records in that writer batch (breach row, latch, outbox, breach Anomaly, process action applied / fence raised per the action) without waiting for the next usage event — proven for tokens AND dollars, per-run AND cumulative; when the Operator raises a breached ceiling above the usage, then the latch rows clear, the breach Anomaly clears and the next crossing re-fires.
ac10: Given a block-action Policy breach that raised a fence with TWO latched reasons (tokens per-run and dollars cumulative), when the Operator raises only the token ceiling above the totals, then the token reason clears, the dollars reason holds and the listener is STILL fenced; raising the dollar ceiling too unfences it (per-reason clearing, pinned).
ac11: Given a bound-label change from any 21-9 path (verb, config write, relaunch, adoption) and a Run creation, then the Run's Policies re-resolve in the same writer job and the published snapshot entry carries the resolution (pinned by a test, as 21-9 pinned the hook call).
ac12: Given hekma policy list|show (--json), create/change/delete with --dry-run, then reads never start a host, writes route through the local Service Host, the dry run reports the matched set and fallback count without writing, and the exit codes follow the frozen table (3 unknown Policy, 2 invalid Selector/limits/action/delete-of-default, 1 store/host).
ac13: Given GET /v0/policies and GET/POST/PATCH/DELETE /v0/policies/{name} with the operator bearer, then CRUD answers 200/201/204, create/change answers include matched and fallbacks, a duplicate name is 409 policy-exists, default cannot be deleted or given a Selector (409 policy-default), a bad body is 400 invalid_body / 422 for a wrong type or unknown field (21-9's status pins), and no credential is 401; every committed change is one Policy event on the bus, in the outbox and on SSE.
ac14: Given the governance vectors, then a policy case kind pins the resolution rules above, vectors_version is 1.3.0, every 1.2.0 case is byte-identical, and the verifier passes.
ac15: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; AI-55 two-pass review done (money code).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-3-policies.md at 5f886e023621 (line 45)
