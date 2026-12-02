+++
id = "int-343zj4"
kind = "intent"
title = "Deferred: a reaper panic ends the reaper silently, with no diagnostic"
created = "2026-12-02"
supersedes = ["int-ay2mvs"]
tags = ["deferred", "status-done", "docs-port-findings"]
source = "_bmad-output/implementation-artifacts/deferred-work.md"
+++

source_spec: docs-port findings item 20 summary: a reaper panic ended silently, with only the panic hook's stderr line.

Status: done (2026-12-02, Islam's ruling to fix it with the retention corrections). A panic in the crash-detection poll, a delayed restart, the provider-host refresh or the reaper task itself now reaches the diagnostic sink installed at the time. A panic that poisoned the engine's locks (every later call panics) is said once, names the fix (end the host's process and start it again) and ends the reaper; other panics are said once per failing stretch, with a recovery note counting the repeats; a restart panic names the agent; a refresh whose push did not finish is pushed again. Code: `crates/hekma-engine/src/reaper_watch.rs`, `Engine::spawn_reaper` in `crates/hekma-engine/src/engine.rs`. Tests: `a_poisoned_engine_is_reported_once_on_the_sink_installed_after_open_and_the_reaper_stops` (poisons the registry lock under the real reaper), `a_list_whose_push_did_not_finish_is_due_and_pushed_again_unchanged`, and the `reaper_watch` unit tests. Reviewed by two passes (AI-55). Docs: docs/troubleshooting.md, docs/embedding.md, CHANGELOG.md, docs/RELEASE_NOTES.md.
Source: _bmad-output/implementation-artifacts/deferred-work.md
