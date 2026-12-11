+++
id = "int-dq1bv9"
kind = "intent"
title = "Deferred: the act rejects the Run's calls and then closed it through the plain close, so an Operator's stop..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@An Operator's stop or drain of a Run with... 6434a116#019d7ca3"
+++

An Operator's stop or drain of a Run with no process recorded the end cause closed. source_spec: docs-port findings item 29 (point 7, ruling dec-z7th03) summary: the act rejects the Run's calls and then closed it through the plain close, so an Operator's stop and a client's own close read the same on run show, the ended event and the compacted summary. evidence: crates/hekma-host/src/control/routes.rs (act_one), crates/hekma-engine/src/domain/runs/ops.rs (close); an_operators_stop_or_drain_of_a_run_with_no_process_names_it_as_the_end_cause and the_hold_family_acts_on_a_wire_runs_calls_by_id_and_through_a_selector failed before the fix (left: "closed", right: "stopped"). resolved: Engine::end_run_for_verb plans, rejects and ends in one writer job and records stopped or drained; a close keeps closed; Runs beneath keep parent-ended. 2026-12-10

Deferred from: From the docs-port findings, item 29 (stop and drain end cause; intent int-tmzkm9, 2026-12-10)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
