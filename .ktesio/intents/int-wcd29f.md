+++
id = "int-wcd29f"
kind = "intent"
title = "Deferred: A wire Run whose budget breached under pause keeps status active while its calls are parked"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A breach latched under pause expired thro... 31a23eea#d5c8c73a"
+++

A breach latched under pause expired through the sweep. source_spec: docs-port findings item 25 ("a pause-held Run can be swept"); ruling dec-y3pvrs (2026-12-03) summary: A wire Run whose budget breached under pause keeps status active while its calls are parked. If the client gave up, the sweep marked it silent after the idle window and ended it (silent-window, keys revoked) after the silent window; the identity's next call opened a fresh Run with a fresh per-run budget, so the pause lifted with no one deciding it. evidence: crates/hekma-engine/src/domain/runs/lease.rs (sweep exempted only status held through the SQL's status = 'active'/'silent'); docs/metering-proxy.md ("a breach latched under pause holds the calls but leaves the Run active"). resolved: the sweep reads RunRecords::parked_runs (PARKED_RUNS_SQL: hold reasons, pause latches on Runs that own no process, paused agents, and every open Run beneath them) and skips those Runs in all three passes, over-fetching the batch by the parked count so they cannot starve it; a re-arm that lifts a pause latch restarts the idle window beneath it (lease::restart_idle_beneath); tests a_breach_latched_under_pause_keeps_its_run_and_the_runs_beneath_it_from_the_sweep, a_process_owners_own_pause_latch_acts_on_its_process_not_on_the_sweep, a_raise_that_lifts_a_wire_pause_restarts_the_idle_window_beneath_it, the_parked_runs_read_walks_small_tables_and_partial_indexes 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
