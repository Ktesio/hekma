+++
id = "int-59s1vq"
kind = "intent"
title = "Selectors on every verb and hekma budget: Tasks & Acceptance (1)"
created = "2026-12-03"
supersedes = ["int-mpc4v5"]
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md@Tasks & Acceptance (1)/#f92b75fb"
+++

Part of: Selectors on every verb and hekma budget

Acceptance checks:
ac1: Given two supervised instances whose open Runs carry team=core and one child Run that inherits the label, when hekma agent stop --selector team=core runs on a terminal, then the CLI lists the three matched Runs (run id, CONTROL, STATUS, instance), asks Stop these 3 Runs? [y/N], and on y stops the two instances (their Runs end, each with its transition events) and reports the child as refused with the announced depth naming that its stop acts on calls (the wire verbs land with the wire-hold story) — the exit code is that refusal's class (4) and the count rides the message; with --json the one shared document shape carries all three results; the child's refusal never stops the other acts (per-Run, never skipped silently).
ac2: Given the same selector over a pipe (no terminal), then the request is refused with exit 2 naming --yes and --dry-run, stdin is never read, and nothing changed; with --yes no prompt appears; with --dry-run each Run's planned outcome prints (would stop / would refuse with the code), nothing is written, and no Service Host is started.
ac3: Given hekma agent pause <run-id> where the Run is a process-owning Run, then the instance pauses exactly as hekma agent pause <name> does (the Run goes held); given resume on a child held by parent-paused, then it is refused naming that its parent holds it; given drain --selector …, then each process-owning Run drains with its own bound and the child cells refuse.
ac4: Given a fenced Run (a latched block with reasons tokens/per-run and dollars/cumulative), when hekma budget set <run-id> --tokens-per-run <above usage> commits, then in the same writer job: the token latch rows clear, the matching fence reason clears PER REASON (the dollars reason holds, the listener stays fenced), the breach Anomaly stays, one limits-changed event lands, and raising the dollar ceiling too unfences (the 21-3 per-reason rule, driven from the budget path — pinned); budget show then reports the resolved ceilings with source run, the headroom, and the remaining latch.
ac5: Given an open Run whose subtree usage is 1M tokens, when hekma budget set --selector … --tokens-per-run 500k commits, then the breach fires AT ONCE for every matched armed Run (breach row, latch, outbox, breach Anomaly, the Breach Action applied) in the same job — no wait for the next usage event; the per-Run results name what fired.
ac6: Given a Run under a Policy ceiling, when hekma budget set sets a LOOSER limit on that Run, then the Run-level limit wins (FR-60 precedence, source run); when --clear tokens-per-run removes it, then the Policy's ceiling applies again and the same re-arm pass runs over the new effective arms (a clear can raise or lower the effective ceiling).
ac7: Given a cumulative token ceiling set with hekma budget set on an open Run — whose per-Run result SAID the limit is Run-scoped, in the human line and in --json, pointing at budget.* config or a Policy for durable limits — when the instance is stopped and started, then the fresh Run does NOT carry the ceiling (no run_limits rows survive; the resolution falls back to the instance/Policy layers; budget show on the new Run names no Run-level limit) — the limit belongs to the Run, like a verb label.
ac8: Given set_run_limits called with LimitActor::Caller and any change that RAISES an effective ceiling (or loosens the action), then it is refused per Run (raise-forbidden) naming the limit; with LimitActor::Operator or Host it commits. (Before the Caller credential classes exist, the Control API maps its one class to Operator; the seam is what 22.x wires.)
ac9: Given hekma budget set naming a child Run with --tokens-cumulative, then it is refused (scope-unavailable: cumulative is the hosting instance's); --breach-action block on a supervised (no wire) Run is refused naming the Metering Source; on an ended Run, run-ended.
ac10: Given POST /v0/runs/select {"selector":"team=core"} with the operator bearer, then it answers {token, runs, matched, expires_at} (≤ MAX_SELECTED_RUNS; more is 400 too-many-runs); acting — POST /v0/runs/stop {"set_token": …} — acts on exactly the listed ids, answers per Run, and consumes the token (a second act is 409 set-token-used); a token from another credential is 403; after the TTL it is 409; a Run that ended between select and act is a per-Run run-ended refusal while the rest act; after a host restart it is 404 (re-select).
ac11: Given hekma label set --selector … after the migration, then the CLI selects through the host, confirms, and applies ONE set-form PATCH; the --json document gains verb: "label" and is otherwise the 21-9 shape; a single-target label keeps today's per-Run route and output.
ac12: Given the governance vectors, then the rearm cases pin the rules above, vectors_version is 1.4.0, every 1.3.0 case is byte-identical, and the verifier passes.
ac13: Given a budget.breach_action-or-ceiling config write on an instance with a fenced open Run, when the write raises the ceiling above the totals, then the same re-arm pass clears the matching reasons (the config-write live un-fence; the 19-2 deferral closes).
ac14: Given a v16 state dir (21-3 + 21-5 merged), then 21-6 adds NO schema step: run_limits already carries (run, dimension, scope, value, action, source, set_at); set tokens are host memory, not records. (If the merged chain's number differs, ride it.)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md at 5f886e023621 (line 42)
