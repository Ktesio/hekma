+++
id = "int-jepf26"
kind = "intent"
title = "Deferred: the hold walk stopped at the first ended Run above a Run (held_ancestor, and through still_held t..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Closing a Run inside a paused agent freed... 5b434336#0c97f3da"
+++

Closing a Run inside a paused agent freed the Runs beneath it. source_spec: docs-port findings item 27 (ruling dec-8gcj5g, intent int-eyz7kc) summary: the hold walk stopped at the first ended Run above a Run (held_ancestor, and through still_held the lift free_below_ended). Pause supervised agent A with child B and grandchild C inside it; when B closed while A was paused, C went back to active (parent-resumed), so the sweep could silence and end it (keys revoked) and hekma release C was accepted. When B ended before the pause, the cascade held C but a release of C was still accepted, and resume on a held C with no wire path named the ended B as paused. evidence: crates/hekma-engine/src/domain/runs/verbs.rs (held_ancestor), crates/hekma-engine/src/domain/runs/ops.rs (free_below_ended, cascade), crates/hekma-engine/src/engine.rs (plan_run_verb, act_on_run); the new tests in lease_stand_tests.rs failed before the fix. resolved: past an ended Run the hold walk counts only a paused agent (an Operator hold or a breach pause latch on or above an ended Run still stops there); the resume restarts the idle window of the Runs it held past an ended Run (lease::parked_under_agent); resume on a held Run names the ancestor that holds it; the sweep's parked read is unchanged (every open Run inside a paused agent is held); tests a_paused_agent_holds_a_grandchild_when_the_run_between_ends, pausing_an_agent_holds_a_grandchild_whose_parent_already_ended, every_run_inside_a_paused_agent_stays_held_past_an_ended_run, an_operator_hold_still_stops_at_a_run_that_ends, stopping_a_paused_agent_ends_a_run_held_past_an_ended_run, a_resume_of_a_child_held_past_an_ended_parent_names_the_paused_agent 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
