+++
id = "int-ve7z8z"
kind = "intent"
title = "One Shim per supervised process: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-24-1-one-shim-per-supervised-process.md@Tasks & Acceptance (2)/#28488f01"
+++

Part of: One Shim per supervised process

Acceptance checks:
ac12: Given a Linux Shim, then it is non-dumpable with RLIMIT_CORE 0 (asserted through the self-report seam); on macOS and Windows the docs state the OS's crash-report behavior honestly.
ac13: Given a Shim-backed Run writing output while no engine is connected, then the attributed logs/output.log keeps growing (the tailer lives in the Shim) and a later logs --follow reads attributed lines with no un-attributed qualifier; given a pre-v22 direct Run in the same state directory, then its raw fallback behavior is unchanged.
ac14: Given an attached acp instance under a Shim whose engine restarts, then the stdio session continues over the reconnected subscription (a round-trip after the restart succeeds without session/load); given a Shim loss, then session/load resumes as today (AD-19's fallback).
ac15: Given SIGTERM to a serving Service Host (Handoff Mode still off in this story), then it drains and stops every Run through the stop RPCs within the bounded window (FR-41 unchanged) and no Shim outlives its stopped child beyond the exit linger; given an engine clean exit of an embedder that never calls stop, then the Shim-owned processes stay alive and are adopted by the next opener (the behavior change is documented in docs/embedding.md).
ac16: Given the scenario start → disconnect → child exit → reconnect across each OS, then exactly one shim event per change lands on the bus, the outbox and SSE, no event, log, diagnostic or CLI output carries a secret, a token or any spawn-spec byte, and check_docs.py's vocabulary holds (no planning ids in user-facing text).
ac17: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass on all three OS legs; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed on the security review's §5/§7 and this spec's threat list) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-1-one-shim-per-supervised-process.md (line 65)
