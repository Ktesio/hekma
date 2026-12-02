+++
id = "int-5zt5b5"
kind = "intent"
title = "Deferred: 21-6 promoted the re-arm unchanged and reviewed the seven multi-engine edges 21-3's round 4 left ..."
created = "2026-12-02"
supersedes = ["int-9bqqxv"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@21-6 promoted the re-arm unchanged and re... 7331d4fe#4b782d15"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (the 21-3 round-4 follow-ups whose trigger named this story) summary: 21-6 promoted the re-arm unchanged and reviewed the seven multi-engine edges 21-3's round 4 left (a stale cached ceiling latching again after a foreign raise, the self-stamped fingerprint, the relaunch re-apply's unwrap_or_default, the reload re-check's lift-before-evaluate window and silent read-error skip, the fingerprint's second resolution and separators, the child's stored Rate, block acting as warn under a degraded cache): none is in the budget job's path (it reads the store inside its writer job, not the cache), so they keep their first-multi-engine-deployment trigger. One sibling 21-6 adds: a budget-job or config-write raise committed by an engine that does NOT supervise the agent unlatches the rows, but the supervising engine's fence only re-checks on a policy-table reload, so its block reason stays up (fail closed) until that engine's next reload or the Run ends — the CLI never hits it (every write goes to the supervising Service Host). The new 21-6 supervisor tests stop their agents with a kill-on-drop guard; the 21-3 tests' 10-minute fake_agent leak on a failed assertion is unchanged. evidence: domain/supervisor/usage.rs, domain/registry_policy.rs, domain/supervisor/tests.rs (KillOnDrop). Trigger: the first multi-engine deployment (embedder plus host), or any report of a latch that never re-fires.

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
