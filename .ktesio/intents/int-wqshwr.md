+++
id = "int-wqshwr"
kind = "intent"
title = "Docs-port item 27: hold, pause, parent-Run and detached-agent doc slips; retention shows a cut-short pass's count"
created = "2026-12-08"
links = ["implements:dec-8papnm"]
supersedes = ["int-02fxwp"]
paths = ["docs", "crates/hekma/src/cli/run.rs", "crates/hekma-engine/src/domain/supervisor/reaper.rs"]
tags = ["docs-port", "docs", "status-done"]
+++

Docs-port findings item 27 (Websites & Content, ktesio.dev#110, checked at main 6b29bddd): doc slips about holds, pauses, parent Runs and detached agents, plus one CLI fix: `hekma run retention` hid the Runs a cut-short first pass compacted. R4 follows the owner's ruling dec-8papnm (the pages describe main).

Acceptance checks:
ac1: announce.md says a Run that can never reach the metering proxy is left alone only by an Operator's hold; pausing an agent holds every open Run inside it.
ac2: commands.md and metering-proxy.md (and the block notes in hosting.md and policies.md) say a hold covers the open Runs beneath, down to the first ended Run, and that a Run beneath that cannot reach the proxy is not held and is swept as usual.
ac3: `hekma run retention` text shows the Runs compacted so far when no pass has finished yet (a first pass cut short) and says no pass has finished; control-api.md and the CompactionState doc say so; a CLI test pins it and failed before the fix.
ac4: runs.md's "Parent Runs" paragraph says what reaches the Runs beneath; runs.md and announce.md say a child Run ends with its parent only inside a supervised agent.
ac5: docs and code comments say a detached start survives a crash or kill of its host, a normal host stop drains it unless it runs in its own Shim with Handoff Mode on, an in-place upgrade stops it unless it runs in its own Shim, and a crash cleanup never stops it.
ac6: commands.md, the adopted-paused note and the release pass's comment say what happens to a paused detached agent at a normal host stop, a Handoff or upgrade release, a crash, and an engine dropped without a shutdown; tests pin the note.
ac7: the comment in dispositions.rs says a child opened later starts held only under a held parent; announce.md says a paused agent's stop ends the Runs inside it.
ac8: troubleshooting.md, get-started.md, agents-in-ci.md and the start_detached comment in spawn.rs describe main: the local Service Host supervises an agent after the command that started it exits.
ac9: CHANGELOG, RELEASE_NOTES and the deferred-work ledger record the round.
