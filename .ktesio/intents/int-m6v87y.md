+++
id = "int-m6v87y"
kind = "intent"
title = "1.6: Survive agent crashes — detection, restart policy, and orphan adoption"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md#1483aa8e"
+++

As an Operator, I want crashes detected and handled by policy, and no orphan processes ever left behind, so that unattended agents are safe to run. (FR-9, NFR-1)

Acceptance checks:
ac1: AC-A (crash detection + restart policy). Given a running Agent Instance whose process exits without a requested stop when the engine detects the exit then the instance is marked failed with the exit cause, and the Restart Policy applies:... (line 22)
ac2: AC-B (orphan adoption / engine-crash recovery). Given spawn write-ahead records (AD-5: instance id + PID + process start-time fingerprint persisted before exec completes) when the engine itself crashes and restarts then records matching ... (line 24)
ac3: Transition-table additions (AD-15). The crash + restart edges join the pure transition table story 1-4/1-5 built. running --> failed (crash detected) is applied by the supervisor as an EVENT-driven edge (a process-exit reaction, NOT an o... (line 28)
ac4: Restart Policy is data, per-instance configurable (AD-15). A RestartPolicy domain value with the three modes never | on-failure | (retained for symmetry, default per AD-15 defaults) drives the executor: on a detected crash of an on-failu... (line 30)
ac5: Crash cause is captured and recorded (AD-14/AD-6). The failed transition carries the exit cause in a TransitionCause (recommended Crashed { detail } / wire tag crashed, carrying the exit code or signal detail) so the log/--json/7-2 consu... (line 32)
ac6: Write-ahead spawn records + start-time fingerprint (AD-5). Before spawn returns a supervised handle (i.e. before exec is considered committed), persist a write-ahead record { instance id, PID, process start-time fingerprint } durably (AD... (line 34)
ac7: Orphan adoption on engine start (AD-5, AC-B). On Engine::open (or an explicit reconcile step it calls), reconcile EVERY write-ahead record against live processes: fingerprint matches a live PID → adopt the process back under supervisio... (line 36)
ac8: Engine-kill integration test (AC-B, NFR-1). An integration test proves the whole guarantee end-to-end: start an instance, simulate an engine crash (drop/kill the engine WITHOUT a graceful stop so the child process survives — the child ... (line 38)
ac9: CLI surface (AD-12). kt agent list / kt agent show <name> (or kt agent status) SURFACE the restart count and, for a failed instance, the failed cause + the active restart policy — honoring the output discipline (AD-12: result → stdou... (line 40)

Status: done
Full text: _bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md
