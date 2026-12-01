+++
id = "int-wyafjc"
kind = "intent"
title = "Crash recovery and registry completeness"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-3-crash-recovery-and-registry-completeness.md#6eae5179"
+++

Problem: 24-1 moved every supervised process into its own Shim and made a crash leave the process alive on both OSes — but it deliberately kept today's adopt-and-continue semantics for every crash, because the mode-dependent rule does not exist: with Handoff Mode off, FR-55/NFR-1/NFR-9 require orphaned processes to be cleaned up and their Runs ended with the cause (NFR-9's fifth clause), and nothing implements that; with Handoff Mode on they must be adopted, and nothing keys the difference on anything durable — the dead host's mode dies with it. The crash halves that 24-2 explicitly lef...

Acceptance checks:
ac1: Given a serving host in Handoff Mode on with two Shim-backed Runs, a call parked at a hold, announced Runs holding Leases and wire Runs mid-traffic, when the host is killed with kill -9 (taskkill /F on the Windows leg) and a new host sta... (line 48)
ac2: Given the same crash with Handoff Mode off, when the next host opens, then each orphaned process-owning Run is stopped through the ordinary ladder (a stop-suppression seam proves no group-level kill and no Shim-side teardown), its Run en... (line 49)
ac3: Given a crash whose dead owner left no posture row (a pre-24-3 directory, an embedder that wrote none), when the next engine opens, then it adopts — no process is stopped, the diagnostic names the unknown posture, and Recovery {posture... (line 50)
ac4: Given calls in flight through the Metering Proxy at the moment of the kill -9, then each client observes its connection end with no HTTP response (the SDK-default retryable transport error — SM-7's client-side measurement), and on the ... (line 51)
ac5: Given a hold parked, a Lease held, a Run record, a bound label, a latched breach and an acked revocation committed before the kill, when the host restarts, then all of them are present and unchanged (within the flush bound; everything ac... (line 52)
ac6: Given a Run whose host was killed mid-probe-wait (a starting row with a live process and a declared readiness probe), when the next engine opens, then the row is classified honestly under the Restart Policy (probe-failed, or adopted with... (line 53)
ac7: Given a Run whose Shim dies while the engine supervises it, then the engine probes the child directly: on Unix a live child keeps supervising with the supervised-degraded Anomaly (stdin refused honestly, the raw log fallback), on Windows... (line 54)
ac8: Given the SM-7 suite's seven scenarios run against a real host with Runs at every Control Depth (the fake agent for supervised, SDK-shaped clients for wire and announced, an OTLP emitter for observed), then the auditor maps every stop/pa... (line 55)
ac9: Given a cleanup, a crash recovery or a Shim-loss path, then every event, notice, --json line and log it produces carries no secret, token, bearer or Run Key (token ids only), user-facing text carries no planning ids, and check_docs.py's ... (line 56)
ac10: Given the drill's sentinel scenario (a sentinel provider key and Run Key through start → hold → crash → restart → reattach), then a byte scan of state.db, its -wal/-shm, the calls store, logs, control.json and serve.log finds no ... (line 57)
ac11: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass on all three OS legs; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed ... (line 58)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-3-crash-recovery-and-registry-completeness.md
