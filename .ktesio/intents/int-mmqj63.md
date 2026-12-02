+++
id = "int-mmqj63"
kind = "intent"
title = "Deferred: The budget job and the config-write re-arm resolve through policy::resolve over store.policies() ..."
created = "2026-12-02"
supersedes = ["int-v4zysd"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The budget job and the config-write re-ar... 477c4ec1#996eb145"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (independent review round 1, L4 — inherited from 21-3) summary: The budget job and the config-write re-arm resolve through policy::resolve over store.policies() directly, not through the registry's cached set and its fail-closed tail (finish_resolution: a degraded cache or a missing default row tightens the action to pause). In that degraded state the budget job can fire a breach at once under the looser resolved action (warn) and the next usage event fire the same crossing again under pause: two breach records for one crossing, and the budget job reporting a looser action than enforcement uses. Only reachable with the default Policy row missing or the policy read failing; 21-3's resolve_run (the config-write path before this story) has the same shape. evidence: domain/runs/limits.rs (resolve_with), domain/registry_limits.rs (rearm_after_config_write), domain/registry_policy.rs (finish_resolution). Trigger: a degraded-state report of a doubled breach, or the next change to the resolution paths — route the budget and config-write jobs through the same fail-closed tail.

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
