+++
id = "int-ebj79f"
kind = "intent"
title = "Deferred: store/retention_task.rs ran each pass as its own tokio::spawn inside the outer task"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Stopping the retention task leaves a pass... 9c6ea629#47803519"
+++

Stopping the retention task leaves a pass already running. source_spec: docs-port findings items 25–26 (found while landing the fixes, 2026-12-03) summary: store/retention_task.rs ran each pass as its own tokio::spawn inside the outer task; Engine::stop_retention aborted only the outer task, and dropping the inner handle detached the pass, so a pass in flight at shutdown kept submitting writer jobs. The writer-job-counting engine tests aborted the task and then counted, so they flaked (and the crash-detection reaper's poll, stopped only after the count, added a job of its own). evidence: a_policy_change_naming_no_policy_is_refused_before_the_supervisor_lock failed in CI on macOS 3 of 3 retries and locally about 1 run in 3. resolved: RetentionTask cancels the pass with the loop (an abort-on-drop guard plus a direct abort); the job-counting tests stop the reaper and the retention task (quiesce_background) before counting; test stopping_the_task_also_stops_a_pass_in_progress (fails without the fix: the pass ran on to the writer's one-second bound); the policy test passed 25 of 25 runs 2026-12-04

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
