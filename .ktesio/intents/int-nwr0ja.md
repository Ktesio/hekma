+++
id = "int-nwr0ja"
kind = "intent"
title = "Handoff Mode and in-place upgrades"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-2-handoff-mode-and-in-place-upgrades.md#914695d7"
+++

Problem: The Shims exist (24-1), holds belong to their Runs (23-4), and the shared Metering Proxy listens on a sticky port (23-1) — but every restart of the Service Host still stops the world: SIGTERM drains and stops every Agent Instance (FR-41's only mode), a hekma self-update leaves the Operator to stop and restart the host by hand (every wire client sees refused connections, every held call's connection breaks without its typed answer), and nobody checks whether the service manager would kill the Shims with the host anyway. Handoff Mode — FR-55's rule that Runs survive the Service H...

Acceptance checks:
ac1: Given a serving host with two Shim-backed Runs and Handoff Mode on, when SIGTERM arrives, then no stop RPC is issued to any Shim (a stop-suppression seam pins it), every held call is answered with the one retryable 503 hekma_hold_interru... (line 51)
ac2: Given the same host with Handoff Mode off, when SIGTERM arrives, then the FR-41 drain runs exactly as today (the bounded ladder, the concurrent stops, the honest roll-up) and no Run survives — the mode switch changes nothing else.
ac3: Given hekma serve --upgrade on a serving host (or the Control API verb, or the signal), when the sequence runs, then: the successor is launched and hellos on the handoff channel with the right version and token; the predecessor stops acc... (line 53)
ac4: Given a held call interrupted by the upgrade, when its client retries, then the retried call lands on the successor, is held again from the first snapshot the successor published (or forwarded if the hold was released), meters to the sam... (line 54)
ac5: Given a successor that dies (a kill seam) before its engine open, when the predecessor notices, then the predecessor resumes full service within a bounded window (writer reopened, accepting again, its Shims reattached through the adopt p... (line 55)
ac6: Given a successor that fails after its engine open (a migration-failure or reattach-failure seam), when it cannot reach ready, then the sequence is forward-only: the successor retries to readiness (or reports handoff {result: partial} na... (line 56)
ac7: Given a second plain hekma serve against the state root at any point — before, during or after the sequence — when it presents no handoff token, then it is refused as today (the holder named, exit 2), and only the tokened successor e... (line 57)
ac8: Given reattach, then no credential changes: a Run Key presented right after the successor's ready is honoured exactly as before, run ids, budgets, latches, Leases and hold reasons are untouched, and a byte scan of state.db, its WAL/SHM a... (line 58)
ac9: Given the service-manager checks, when the host starts under systemd with KillMode=control-group (an INVOCATION_ID + query seam), then the startup warning names the setting and the risk, handoff_check reads unsafe on every surface, and t... (line 59)
ac10: Given the flip (T11), when the acceptance suites named above are green on all three OS legs in CI, then a hekma serve started with no flag and no env runs Handoff Mode by default (SIGTERM releases, a --no-handoff host still drains), and ... (line 60)
ac11: Given hekma self-update with a serving host and a newer release (manual-channel seams), when the binaries are replaced, then the upgrade verb is called through the host, the handoff runs, and the command reports the outcome; with --no-re... (line 61)
ac12: Given the pre-Shim edge: a direct-record Run still running from before the Shim stories, when SIGTERM arrives in Handoff Mode, then the Run is released, not stopped — on Unix it survives for the direct adopt path; on Windows it dies wi... (line 62)
ac13: Given hekma serve --upgrade with no host serving the state root, when the CLI routes it, then the command refuses with a remediation (start the host first) and exits in the existing usage class; given the Control API upgrade route presen... (line 63)
ac14: Given any handoff or upgrade path, then every event, notice, --json line and log the sequence produces carries no secret, token, bearer or Run Key (token ids only), user-facing text carries no planning ids, and check_docs.py's vocabulary... (line 64)
ac15: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass on all three OS legs; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed ... (line 65)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-2-handoff-mode-and-in-place-upgrades.md
