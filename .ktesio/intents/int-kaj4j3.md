+++
id = "int-kaj4j3"
kind = "intent"
title = "Deferred: hosting.md, commands.md and comments in hekma-host, engine.rs, recovery.rs, the supervisor and th..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = '_bmad-output/implementation-artifacts/deferred-work.md@"A detached start outlives any host" rema... 5811a8fb#abb9f132'
+++

"A detached start outlives any host" remained in docs and comments; the paused-detached story described a per-command release. source_spec: docs-port findings item 27 (items 5, 6; ruling dec-frg4th) summary: hosting.md, commands.md and comments in hekma-host, engine.rs, recovery.rs, the supervisor and the CLI said a detached start was asked to outlive any host. commands.md and the adopted-paused notice said a paused detached agent is woken and released when its holding session exits; a normal host stop drains it (SIGCONT first only so the stop lands), a Handoff or upgrade release keeps a Shim-held one paused, and the wake-and-release pass runs only for an engine dropped without a shutdown. evidence: shutdown.rs drain_plan/release_and_drain, lifecycle.rs stop and release_detached_paused, reaper.rs adopted-paused note. resolved: docs, comments and the notice corrected; tests in supervisor/tests.rs and tests/adoption.rs pin the notice 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
