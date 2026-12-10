+++
id = "int-qccn8h"
kind = "intent"
title = "Deferred: an agent a budget pause could not pause stays running, and a resume is refused at the transition ..."
created = "2026-12-10"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A refused resume of a running agent said ... 361bab69#f5461858"
+++

A refused resume of a running agent said nothing about the budget pause that parks its calls, and the docs said every resume does. source_spec: docs-port findings item 28 (item 2, ruling dec-tfgtat) summary: an agent a budget pause could not pause stays running, and a resume is refused at the transition gate (exit 4, HTTP 409) before parked_after_resume is read, so the headline case of "the budget could not pause it" never got the note docs/commands.md, docs/metering-proxy.md, docs/control-api.md and the CHANGELOG said every resume gave. evidence: crates/hekma-engine/src/domain/supervisor/lifecycle.rs (suspend_or_resume's transition gate), crates/hekma-engine/src/domain/transition.rs; the new tests failed before the fix (a_refused_resume_of_a_running_agent_its_budget_could_not_pause_says_what_parks_its_calls in crates/hekma/tests/hold_cli.rs: the refusal had no stay parked). resolved: Engine::parked_when_resume_refused shares parked_after_resume's test (budget_parking); the Control API's 409 carries error.still_parked and ends error.message with it on the instance, Run and Selector routes; the CLI says it beside its exit-4 diagnostic (CallError::EngineParked); the docs say a resume that goes through says so 2026-12-09. Review fix (dec-r9yn40, superseding dec-tfgtat): the refusal said a resume cannot lift the latch even for a pending one, which pausing the agent and resuming it does lift; it now says so by latch state (resume_refusal_why: could-not-pause, pending, mixed), and reads the hint only while the agent still runs, under the same registry read as its reach (test a_refused_resume_of_an_agent_with_a_pending_budget_pause_does_not_say_it_could_not_pause failed before with the "cannot lift" ending) 2026-12-09

Deferred from: From the docs-port findings, item 28 (resume refusal; intent int-j3vt2e superseding int-f2yxaq, 2026-12-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46b1cb314225
