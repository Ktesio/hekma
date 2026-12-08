+++
id = "int-8qzk6p"
kind = "intent"
title = "Deferred: policy_breach_plan.rs repeats level_action (runs/limits.rs), the bound-label match of policy_matc..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Policy breach plan copies three piece... 14b0e199#124dc7d3"
+++

The Policy breach plan copies three pieces of the write's logic. source_spec: docs-port findings item 27 (review, 2026-12-05) summary: policy_breach_plan.rs repeats level_action (runs/limits.rs), the bound-label match of policy_matched_runs and the planned Policy set of planned_policy_set (registry_policy.rs), because those files were held for another change. An edit to one side without the other would let the plan say nothing fires where the write breaches. evidence: crates/hekma-engine/src/domain/policy_breach_plan.rs (level_action, matched_facts, the set merge in plan_policy_breaches). Trigger: the next change to either file; make those helpers pub(crate) and call them from the plan. resolved: level_action, planned_policy_set, SelectorSet and policy_matched_runs are pub(crate) and the plan calls them; level_rate prices a child's dollar arm with its agent's Rate in both the Policy plan and the budget set plan; the policy_breach_plan::tests::parity tests run the plan and then the real Policy write over an owner, children under Policy, Caller and Run actions, a cumulative scope, flat-Rate dollars, a latch under another action, a child priced by its agent's Rate and a Run with no agent, and assert the same breaches 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
