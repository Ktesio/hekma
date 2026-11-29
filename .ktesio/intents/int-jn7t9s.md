+++
id = "int-jn7t9s"
kind = "intent"
title = "Deferred: The Caller authority rule is a seam: LimitActor::Caller may only tighten (raise-forbidden), but n..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-6-selectors-and-...~2#e67296ac"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: Where a set limit lives; What 21-6 does NOT do) summary: The Caller authority rule is a seam: LimitActor::Caller may only tighten (raise-forbidden), but no surface issues a Caller credential yet — the Control API maps its one bearer class to Operator, the CLI is the Operator. Since the first review round a Caller writes its OWN layer (caller.* rows), applied only where tighter than every other layer, so a later Operator, Host or Policy tightening wins again; open for 22.x: whether an Operator or Host --clear should also r...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
