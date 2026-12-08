+++
id = "int-ztcjk3"
kind = "intent"
title = "Deferred: the re-arm pass ran only for a Run with an agent (if let Some(instance) in domain/runs/limits.rs ..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A breach latched on a Run with no agent w... 484a6eeb#a8388285"
+++

A breach latched on a Run with no agent was never lifted by a raise, a clear or a Policy change. source_spec: docs-port findings item 27 (bug) summary: the re-arm pass ran only for a Run with an agent (if let Some(instance) in domain/runs/limits.rs apply_limits and the Policy job in domain/registry_policy.rs), so a binding's Run latched under pause or block kept its run_latches row after hekma budget set raised the ceiling, after --clear, and after a Policy raise: new calls stayed parked (timing out) or refused 402 until the Run ended. The code predates the sweep change that now spares paused Runs, which made it stick for the Run's whole life. evidence: registry_limits_tests::a_raise_or_clear_lifts_the_latch_on_a_run_with_no_agent, metering_proxy::block_refuses_a_wire_runs_next_call_and_lets_safe_methods_pass (Policy raise), metering_proxy::raising_a_bindings_run_ceiling_lifts_its_pause_and_the_next_call_is_served, each failing before the fix. resolved: re_arm and level_totals take an optional agent (a Run with no agent reads its own rollup; it has no cumulative level); both callers re-arm a Run with no agent; a dry run reports the re-arm; on Islam's ruling (2026-12-05) a lowering on such a Run now breaches at once too (the same pipeline evaluation its next proxied call would run), tests lowering_a_bindings_run_ceiling_below_its_usage_refuses_the_next_call and the extended unit test 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
