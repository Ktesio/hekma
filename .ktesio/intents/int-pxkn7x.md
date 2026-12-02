+++
id = "int-pxkn7x"
kind = "intent"
title = "Deferred: For the Caller authority rule, a Breach Action's tightness is the Policy tie order (warn < pause ..."
created = "2026-12-02"
supersedes = ["int-03sn23"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@For the Caller authority rule, a Breach A... 97af308e#670e23fb"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (independent review round 1, L2 — a product question for the owner) summary: For the Caller authority rule, a Breach Action's tightness is the Policy tie order (warn < pause < stop < block), so a Caller may change its Run's stop to block as a "tightening". block is cooperative — it fences the model calls at the Metering Proxy, and an agent that calls its provider directly is not fenced — so the workload itself could trade a process kill for a fence it can bypass. Latent: no surface issues a Caller credential yet (every route is the Operator). Whether block and stop/pause are comparable for authority, or need an order of their own, is the owner's call. evidence: domain/runs/policy.rs (action_tightness), domain/runs/limits.rs (caller_loosens, the authority check in plan_limits). Trigger: stories 22.x (the first Caller credential class) — decide the authority order before a Caller can set an action. interim: story 22-1 (2026-11-12) made it reachable and took the conservative reading until the owner rules — a Caller's block never replaces pause or stop (refused raise-forbidden at write, and ignored by the resolver: policy::caller_action_tightens; governance case policy-caller-block-never-replaces-stop). block over warn is still a Caller tightening. Re-pointed trigger: the owner's ruling on the authority order (Islam).

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
