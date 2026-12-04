+++
id = "int-se4d45"
kind = "intent"
title = "Stopping the retention task stops a pass in progress"
created = "2026-12-04"
supersedes = ["int-39yf3a"]
paths = ["crates/hekma-engine/src/store/retention_task.rs"]
tags = ["docs-port", "retention", "status-done"]
+++

Found while landing the docs-port items 25–26 fixes: Engine::stop_retention aborted only the retention loop; the pass it was running (its own task) was detached and kept queueing writer jobs after a shutdown began. The writer-job-counting engine tests flaked on it (and on the crash-detection reaper's poll), failing CI.

Acceptance:
- ac1: stopping the retention task cancels a pass in progress (a pass waiting on the writer ends at once, not at the writer's one-second bound).
- ac2: the writer-job-counting engine tests stop every background writer before they count, and pass repeatedly.
- ac3: the CHANGELOG says so.
