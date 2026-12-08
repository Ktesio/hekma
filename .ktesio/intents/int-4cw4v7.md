+++
id = "int-4cw4v7"
kind = "intent"
title = "Deferred: Engine::plan_policy_breaches breach-checks only Runs that belong to an agent, as the Policy write..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Policy breach plan follows today's wr... 89ec450e#72481b54"
+++

The Policy breach plan follows today's write: Runs with no agent are not planned. source_spec: docs-port findings item 27 (found while landing it, 2026-12-05) summary: Engine::plan_policy_breaches breach-checks only Runs that belong to an agent, as the Policy write does on main. A change that makes the write breach Runs with no agent of their own must extend the plan the same way, or the CLI will not warn about those Runs. evidence: crates/hekma-engine/src/domain/policy_breach_plan.rs (matched_facts skips Runs with no instance). Trigger: the change that breach-checks Runs with no agent. resolved: after the no-agent fix merged, the plan checks a Run with no agent on its own level (no agent inputs, no cumulative scope) and plans it as breaching, as the host serving the metering proxy does; budget set plans through the host's own dry run; the parity test a_run_with_no_agent_breaches_as_planned runs the plan and then the real write 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
