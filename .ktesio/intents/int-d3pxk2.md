+++
id = "int-d3pxk2"
kind = "intent"
title = "Selectors on every verb and hekma budget"
created = "2026-12-01"
supersedes = ["int-w56cde"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md#c1a6ea51"
+++

Problem: FR-50's acting half does not exist. Every lifecycle verb still addresses one Agent Instance by name; the only Selector fan-out is hekma label's, and it is CLI-local — the Control API has no Selector resolution, no set token (the 21-9 deferral, Fibery 608), so a Host cannot act on a set at all. There is no hekma budget: an Operator reads limits through per-instance config, and a limit set on a *Run* exists only where 21-2 put it (child Runs at open). The within-Run latch re-arm and the live un-fence exist only for the Policy trigger (21-3); raising a ceiling through any other path...

Acceptance checks:
ac1: Given two supervised instances whose open Runs carry team=core and one child Run that inherits the label, when hekma agent stop --selector team=core runs on a terminal, then the CLI lists the three matched Runs (run id, CONTROL, STATUS, ... (line 42)
ac2: Given the same selector over a pipe (no terminal), then the request is refused with exit 2 naming --yes and --dry-run, stdin is never read, and nothing changed; with --yes no prompt appears; with --dry-run each Run's planned outcome prin... (line 43)
ac3: Given hekma agent pause <run-id> where the Run is a process-owning Run, then the instance pauses exactly as hekma agent pause <name> does (the Run goes held); given resume on a child held by parent-paused, then it is refused naming that ... (line 44)
ac4: Given a fenced Run (a latched block with reasons tokens/per-run and dollars/cumulative), when hekma budget set <run-id> --tokens-per-run <above usage> commits, then in the same writer job: the token latch rows clear, the matching fence r... (line 45)
ac5: Given an open Run whose subtree usage is 1M tokens, when hekma budget set --selector … --tokens-per-run 500k commits, then the breach fires AT ONCE for every matched armed Run (breach row, latch, outbox, breach Anomaly, the Breach Acti... (line 46)
ac6: Given a Run under a Policy ceiling, when hekma budget set sets a LOOSER limit on that Run, then the Run-level limit wins (FR-60 precedence, source run); when --clear tokens-per-run removes it, then the Policy's ceiling applies again and ... (line 47)
ac7: Given a cumulative token ceiling set with hekma budget set on an open Run — whose per-Run result SAID the limit is Run-scoped, in the human line and in --json, pointing at budget.* config or a Policy for durable limits — when the ins... (line 48)
ac8: Given set_run_limits called with LimitActor::Caller and any change that RAISES an effective ceiling (or loosens the action), then it is refused per Run (raise-forbidden) naming the limit; with LimitActor::Operator or Host it commits. (Be... (line 49)
ac9: Given hekma budget set naming a child Run with --tokens-cumulative, then it is refused (scope-unavailable: cumulative is the hosting instance's); --breach-action block on a supervised (no wire) Run is refused naming the Metering Source; ... (line 50)
ac10: Given POST /v0/runs/select {"selector":"team=core"} with the operator bearer, then it answers {token, runs, matched, expires_at} (≤ MAX_SELECTED_RUNS; more is 400 too-many-runs); acting — POST /v0/runs/stop {"set_token": …} — act... (line 51)
ac11: Given hekma label set --selector … after the migration, then the CLI selects through the host, confirms, and applies ONE set-form PATCH; the --json document gains verb: "label" and is otherwise the 21-9 shape; a single-target label kee... (line 52)
ac12: Given the governance vectors, then the rearm cases pin the rules above, vectors_version is 1.4.0, every 1.3.0 case is byte-identical, and the verifier passes.
ac13: Given a budget.breach_action-or-ceiling config write on an instance with a fenced open Run, when the write raises the ceiling above the totals, then the same re-arm pass clears the matching reasons (the config-write live un-fence; the 19... (line 54)
ac14: Given a v16 state dir (21-3 + 21-5 merged), then 21-6 adds NO schema step: run_limits already carries (run, dimension, scope, value, action, source, set_at); set tokens are host memory, not records. (If the merged chain's number differs,... (line 55)
ac15: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; AI-55 two-pass review done (money code: the budget job and the re-arm paths).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md
