+++
id = "int-03sn23"
kind = "intent"
title = "Deferred: For the Caller authority rule, a Breach Action's tightness is the Policy tie order (warn < pause ..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-6-selectors-and-...~9#c9165748"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (independent review round 1, L2 — a product question for the owner) summary: For the Caller authority rule, a Breach Action's tightness is the Policy tie order (warn < pause < stop < block), so a Caller may change its Run's stop to block as a "tightening". block is cooperative — it fences the model calls at the Metering Proxy, and an agent that calls its provider directly is not fenced — so the workload itself could trade a process kill for a fence it can bypass. Latent: no surface issues a Caller credential yet (every route is the ...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
