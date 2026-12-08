+++
id = "int-v0zd0a"
kind = "intent"
title = "Deferred: The reaper's background task drops its JoinHandle, so a panic ends it for the engine's life with ..."
created = "2026-12-08"
supersedes = ["int-haafny"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The reaper's background task drops its Jo... 1f648217#3f7bec8e"
+++

source_spec: docs-port findings item 20 (same review; pre-existing) summary: The reaper's background task drops its JoinHandle, so a panic ends it for the engine's life with only the default panic-hook line on stderr, not a diagnostic. The retention task now reports its panics; the reaper does not. evidence: crates/hekma-engine/src/domain/supervisor/reaper.rs. Trigger: the next reaper change; report a panic through the diagnostic sink as retention_task.rs does. resolved: docs-port findings item 20, on Islam's ruling of 2026-12-02 (crates/hekma-engine/src/reaper_watch.rs and Engine::spawn_reaper: a panic in the poll, a delayed restart, the provider-host refresh or the reaper task itself reaches the diagnostic sink installed at the time; one that poisoned the engine's locks is said once and ends the reaper, others once per failing stretch with a recovery note; test a_poisoned_engine_is_reported_once_on_the_sink_installed_after_open_and_the_reaper_stops and the reaper_watch unit tests; AI-55 two-pass review) 2026-12-02

Deferred from: From the docs-port findings, retention and compaction (item 20) — review, 2026-12-02
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
