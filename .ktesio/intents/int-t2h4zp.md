+++
id = "int-t2h4zp"
kind = "intent"
title = "Deferred: hekma hold (or pause on a run id) set only its target held"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@An Operator hold did not reach the wire R... 2ab5a215#71978f04"
+++

An Operator hold did not reach the wire Runs already beneath it. source_spec: docs-port findings item 25; ruling dec-y3pvrs (2026-12-03) summary: hekma hold (or pause on a run id) set only its target held; existing wire descendants kept active (their calls parked, since a hold applies to every Run beneath it) and were silenced and ended by the sweep. Children opened under the hold started held but stayed held after the release. evidence: crates/hekma-engine/src/domain/runs/dispositions.rs (apply moved only the target); docs/metering-proxy.md ("a reason on a Run applies to every Run beneath it"). resolved: a hold cascades held (parent-paused) to every open active or silent Run beneath it that owns no process, a release cascades active (parent-resumed) to every held Run beneath it that nothing else holds, a release under a still-held ancestor leaves the Run held, and freed Runs restart their idle window at the release; tests an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them, a_release_leaves_held_what_something_else_still_holds, the_sweep_reads_an_operator_hold_on_an_ancestor_not_only_the_runs_own_status, releasing_a_held_parent_releases_the_children_opened_under_it (it pinned the child staying held) 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
