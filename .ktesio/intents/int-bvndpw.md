+++
id = "int-bvndpw"
kind = "intent"
title = "One Shim per supervised process"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-1-one-shim-per-supervised-process.md#b8fb9528"
+++

Problem: The engine process IS the supervisor: it spawns each agent into a process group / Job Object it holds, owns the stdin/stdout pipes, the raw-log redirects and the output.log tailer, and writes the write-ahead spawn record only AFTER exec plus a ~300 ms startup watch (AD-5's recorded orphan window). Whatever happens to the engine therefore happens to every agent — asymmetrically: a crashed engine leaves Unix agents alive to be adopted, while Windows agents die with it through Job kill-on-close; an adopted process loses its stdin pipe and its attributed log goes stale between comman...

Acceptance checks:
ac1: Given hekma --help on any OS, then no shim entry appears; given hekma shim --help, then it prints its usage marked internal with the protocol version and never a secret; given hekma shim invoked without the engine-provided arguments, the... (line 54)
ac2: Given a supervised start under the Shim backend, then exactly one Shim process exists for the launched child, it is detached from the engine's session (it and the child survive the engine process's exit on Unix AND Windows), the spawn re... (line 55)
ac3: Given the frozen ProcessBackend RPC surface driven through a live Shim (stop's graceful window and escalation, pause/resume dispatch, poll transitions, the bounded stdin write), then every existing lifecycle/stop-ladder/pause-qualifier/s... (line 56)
ac4: Given a child that exits while its engine is connected, then the engine learns the exit code from the Shim's pushed exit frame (no poll needed inside the window — pinned by a poll-suppression seam) and the record settle path runs exact... (line 57)
ac5: Given kill -9 of the supervising engine and a restart on Unix, then the live Shim is reconnected (claim CAS'd to the new engine, one shim connected event), supervision continues on the SAME Run with budgets, latches and the Run Key gener... (line 58)
ac6: Given the same kill -9 and restart on the Windows CI leg, then the agent process is still alive (the Job handle lives in the Shim; the engine's death closed nothing) and the Run stays running — the Unix/Windows survival asymmetry is cl... (line 59)
ac7: Given the Shim's socket directory on Unix, then it exists with mode 0700 (a wider mode is a surfaced error at start), socket names stay under the sun_path limit, and a connection from a peer whose uid is not the owner's is refused before... (line 60)
ac8: Given a second engine hello while another engine holds the Shim connection, then it answers busy and the caller reports, never kills; given a Shim answering a protocol version outside {the engine's own, the previous minor}, then the engi... (line 61)
ac9: Given an upgrade of a pre-v22 state directory with a live detached Run, then user_version becomes 22, the owner/lease columns are renamed the ownership claim (a leased row's lease becomes the claim; an owned row's owner does), the Run ke... (line 62)
ac10: Given the 22-1 deferral this story owns, then the pre-record window is gone: the Run Key's hash commits with the launch record strictly before the child exists, so a request presenting the key is recognized from the first moment the proc... (line 63)
ac11: Given the custody posture (R2.3's Shim half, R2.4, T8.5), then the Shim process is spawned with a cleared environment (a sentinel provider variable in the engine's environment is absent from the Shim's, asserted through its status self-r... (line 64)
ac12: Given a Linux Shim, then it is non-dumpable with RLIMIT_CORE 0 (asserted through the self-report seam); on macOS and Windows the docs state the OS's crash-report behavior honestly.
ac13: Given a Shim-backed Run writing output while no engine is connected, then the attributed logs/output.log keeps growing (the tailer lives in the Shim) and a later logs --follow reads attributed lines with no un-attributed qualifier; given... (line 66)
ac14: Given an attached acp instance under a Shim whose engine restarts, then the stdio session continues over the reconnected subscription (a round-trip after the restart succeeds without session/load); given a Shim loss, then session/load re... (line 67)
ac15: Given SIGTERM to a serving Service Host (Handoff Mode still off in this story), then it drains and stops every Run through the stop RPCs within the bounded window (FR-41 unchanged) and no Shim outlives its stopped child beyond the exit l... (line 68)
ac16: Given the scenario start → disconnect → child exit → reconnect across each OS, then exactly one shim event per change lands on the bus, the outbox and SSE, no event, log, diagnostic or CLI output carries a secret, a token or any sp... (line 69)
ac17: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass on all three OS legs; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed ... (line 70)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-1-one-shim-per-supervised-process.md
