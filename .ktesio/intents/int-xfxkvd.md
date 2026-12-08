+++
id = "int-xfxkvd"
kind = "intent"
title = "Deferred: engine::tests::a_policy_change_naming_no_policy_is_refused_before_the_supervisor_lock counts writ..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A flaky writer-job count in an engine tes... 3d78be6c#87bf5e5d"
+++

A flaky writer-job count in an engine test (found while gating, not fixed). source_spec: docs-port findings item 25 (gate run, 2026-12-03) summary: engine::tests::a_policy_change_naming_no_policy_is_refused_before_the_supervisor_lock counts writer jobs around a refused Policy change and sometimes sees one extra job (left: 7, right: 6): run alone on this Mac it failed 3 of 4 times, and it passed in two full workspace runs. The test aborts the retention task and posts a barrier job before counting, but a pass already running on a blocking thread is not stopped by abort(), so its job can land after the barrier. It fails on the base commit 51d06bc7 too (2 of 3 runs alone), so it predates the sweep change. That change does add one writer job at engine open (it sets the Lease term on the writer's store), but Engine::open waits for that job to finish, so it lands before the test's barrier and its before count, here and in an_active_run_key_on_the_refresh_route_is_unknown_and_costs_no_job, which counts the same way. evidence: crates/hekma-engine/src/engine.rs (the test; the retention spawn). Trigger: the next change to the retention task or this test; wait for the retention pass to finish (or start the engine without it) before counting. resolved: the retention-stop fix (Ktesio/hekma#517): stopping the retention task now cancels a pass in progress, and the job-counting tests stop the reaper and the retention task before they count 2026-12-04

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
