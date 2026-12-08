+++
id = "int-hdbrzj"
kind = "intent"
title = "Deferred: Hold wire Run A, so its wire child B is cascade-held"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A held Run that ended left the Runs it he... f2b157ed#89f021d3"
+++

A held Run that ended left the Runs it held stuck held (two-pass review of PR #513). source_spec: docs-port findings item 25, review of PR #513 (both passes) summary: Hold wire Run A, so its wire child B is cascade-held; A ends (closed, or its binding removed). The snapshot chain and the parked read stop at ended A, so B's calls passed while B read held; the sweep never reads held, so B never ended and its keys stayed live; hekma release B was refused because held_ancestor walked through ended A and found its hold row. The same end on a pause-latched A left B unswept-from-a-fresh-window. evidence: crates/hekma-engine/src/domain/runs/verbs.rs (held_ancestor), crates/hekma-engine/src/domain/runs/ops.rs (move_to). resolved: held_ancestor stops at the first ended ancestor; a Run that owns no process and ends frees the held Runs beneath it that nothing else holds (ops::free_below_ended, parent-resumed) and restarts the idle window of every Run it parked (lease::parked_below read before the end, lease::restart_idle after); the process cascade's own ends skip it; tests a_held_run_that_ends_frees_the_runs_it_held_beneath_it, a_pause_latched_run_that_ends_frees_the_runs_it_parked, a_held_child_left_under_an_ended_hold_releases_for_real 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
