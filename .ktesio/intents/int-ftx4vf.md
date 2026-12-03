+++
id = "int-ftx4vf"
kind = "intent"
title = "Deferred: Not built yet: the full kill -9 drill matrix (a parked hold, in-flight calls, Leases and wire/ann..."
created = "2026-12-03"
supersedes = ["int-drkqnj"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Not built yet e313957f#cb346c53"
+++

source_spec: spec-24-3-crash-recovery-and-registry-completeness.md (T5, T6, T7) summary: Not built yet: the full kill -9 drill matrix (a parked hold, in-flight calls, Leases and wire/announced Runs, both modes, the Windows taskkill /F leg); SM-7's auditor (built in phase 4, asserted in six scenarios; still missing: the socket-activated scenario and an SDK-shaped client harness); the flush-bound measurement and its docs (stated in phase 8: the writer's 250 ms / 512-record batch, pinned by a unit test; a measured kill-during-batch drill is still open).
Phases 5, 7 and 9 add the drills for committed governance, Leases (held and lapsed while no host runs) and the recovery event. Still open: the Windows leg, and CLI --json fields derived from the event.
Phase 1 tests the posture split with a real SIGKILL on Unix only. evidence: crates/hekma/tests/shim_cli.rs. Trigger: 24-3 phase 2 and 3. resolved-in-part by story 24-3 (2026-12-01): SM-7's auditor (hekma_conformance::sm7), the flush-bound statement in docs/hosting.md, and kill -9 drills for committed governance, parked calls and Leases landed; the in-flight-call and wire Run drills, the socket-activated scenario, the SDK-shaped client harness, a measured kill-during-batch drill and the Windows taskkill /F leg remain. Trigger: the next 24-3 drill pass.

Deferred from: From spec-24-3 (crash recovery and registry completeness) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
