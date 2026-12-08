+++
id = "int-ctxx80"
kind = "intent"
title = "Deferred: release_and_drain releases only the handles this engine holds"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A Handoff Mode stop or upgrade still stop... e0056b19#682c8700"
+++

A Handoff Mode stop or upgrade still stops a Shim-held agent this host never reconnected to. source_spec: docs-port findings item 26 (bug 1 two-pass review, 2026-12-03) summary: release_and_drain releases only the handles this engine holds; drain_except then stops every Running/Paused Fleet row it did not release, re-acquiring the process on demand. An agent the open skipped (its record still named a live engine because that engine's release write failed, or its Shim stayed busy past the grace) is therefore stopped at the next Handoff Mode stop or in-place upgrade, which Handoff Mode promises to keep. The skip itself is now named in the took over notice and HostRecovery.skipped. evidence: crates/hekma-engine/src/shutdown.rs (drain_except over drain_plan), crates/hekma-engine/src/domain/supervisor/mod.rs release_shim_held. Reachable only after a failed release write or a Shim busy for over 2 seconds; not proven unreachable.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
