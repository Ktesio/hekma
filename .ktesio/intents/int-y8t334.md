+++
id = "int-y8t334"
kind = "intent"
title = "Deferred: the row of an agent's own Run, resumed as the agent, words only the agent's budget latch (parked_..."
created = "2026-12-12"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A resumed agent's own Run that an Operato... 2f71d9dd#e6463d6e"
+++

A resumed agent's own Run that an Operator hold still parked answered resumed with no still_parked. source_spec: docs-port findings item 31 (point 1 review, intent int-sm5vxj) summary: the row of an agent's own Run, resumed as the agent, words only the agent's budget latch (parked_after_resume). A hold on that Run through its Run Key, or on a Run above it, still parks its keyed calls, and the row says nothing of it. The single-Run route and the set route answer the same. evidence: act_one and parked_after_set in crates/hekma-host/src/control/routes.rs (the agent branches) and Engine::parked_after_resume were the code read; then a_resumed_agent_is_told_an_operator_hold_on_its_run_still_parks_its_keyed_calls (hekma-engine, metering_proxy.rs) failed at parked_after_resume("held-agent") with None where the hold stood (panic said). a_resumed_agent_is_told_an_operator_hold_on_its_own_run_still_parks_its_keyed_calls (hekma-host, routes.rs) was run against origin/main's engine.rs and snapshot.rs and failed at the instance-route assertion (routes.rs:3578), getting None. Review round, on the first fix: a_resume_does_not_say_calls_are_parked_that_a_reject_or_a_refusing_breach_refuses failed w […] n the agent's own Run beside the budget pause sentence (Islam's ruling 2026-12-11, dec-k64v8q); the instance, single-Run and set routes and the CLI all read them. Both say nothing when a reject or a refusing breach refuses the calls (the snapshot's still_parked test), the budget sentence included. A refused resume of a running agent now names the hold too, with the budget pause or alone. docs/commands.md, docs/control-api.md, docs/metering-proxy.md, CHANGELOG and RELEASE_NOTES say it. 2026-12-11
(585 bytes left out here; the whole entry is in _bmad-output/implementation-artifacts/deferred-work.md)

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
