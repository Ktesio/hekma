+++
id = "int-w8wb85"
kind = "intent"
title = "Deferred: The Caller authority rule is a seam: LimitActor::Caller may only tighten (raise-forbidden), but n..."
created = "2026-12-08"
supersedes = ["int-6mamxd"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Caller authority rule is a seam: Limi... e6b91849#88f3b491"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: Where a set limit lives; What 21-6 does NOT do) summary: The Caller authority rule is a seam: LimitActor::Caller may only tighten (raise-forbidden), but no surface issues a Caller credential yet — the Control API maps its one bearer class to Operator, the CLI is the Operator. Since the first review round a Caller writes its OWN layer (caller.* rows), applied only where tighter than every other layer, so a later Operator, Host or Policy tightening wins again; open for 22.x: whether an Operator or Host --clear should also reach the Caller's layer (today each actor class edits only its own layer, so an Operator cannot lift a Caller's self-imposed limit), and how the Caller layer is surfaced to the Caller itself. evidence: domain/runs/limits.rs (plan_limits authority check), crates/hekma-host/src/control/routes.rs (LimitActor::Operator). Trigger: stories 22.x (Run Keys and announce credential classes) — map those classes to Caller/Host. resolved: story 22-1 (2026-11-12) — a Run Key maps to RunActor::Caller (→ LimitActor::Caller) on PATCH /v0/runs/{id}/limits, within its own subtree and re-validated in the job. The open question is decided: an Operator or Host --clear also clears the field in the Caller's layer (the Operator outranks; domain/runs/limits.rs plan_limits caller_cleared, pinned by an_operator_clear_lifts_a_callers_row_too_the_operator_outranks); an Operator SET never touches the Caller layer. The Caller layer is not surfaced to the Caller itself (a Run Key has no read route — AD-20); limits-changed now names the layer it describes (limits_layer).

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
