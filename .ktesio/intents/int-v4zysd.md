+++
id = "int-v4zysd"
kind = "intent"
title = "Deferred: The budget job and the config-write re-arm resolve through policy::resolve over store.policies() ..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-6-selectors-and-...~10#029d8a0d"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (independent review round 1, L4 — inherited from 21-3) summary: The budget job and the config-write re-arm resolve through policy::resolve over store.policies() directly, not through the registry's cached set and its fail-closed tail (finish_resolution: a degraded cache or a missing default row tightens the action to pause). In that degraded state the budget job can fire a breach at once under the looser resolved action (warn) and the next usage event fire the same crossing again under pause: two breach records for one crossing, and the...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
