+++
id = "int-yj8syk"
kind = "intent"
title = "Deferred: A --dry-run of hekma budget set plans the re-arm and breach-at-once over the Run's OWN level (the..."
created = "2026-12-02"
supersedes = ["int-ptvtxk"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A --dry-run of hekma budget set plans the... b4c8f29c#c1f9d0e4"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (the budget job's dry run) summary: A --dry-run of hekma budget set plans the re-arm and breach-at-once over the Run's OWN level (the pure governance::rearm), while the act evaluates the full ancestor chain; on a child Run the plan can miss a breach an ancestor's ceiling would fire, and it never applies a process action. Reported as planned, subject to the act. The opposite gap too (review round 1, L5): the dry run reports what WOULD fire from the pure rule even for an instance no engine supervises here, where the act only re-arms and the lowering waits for the supervising engine — "subject to act" in the docs covers it. evidence: domain/runs/limits.rs (plan_limits, LimitsPlan::dry_outcome). Trigger: an operator report of a dry run that under-reported a breach, or the ancestor-chain dry run a later story needs.

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
