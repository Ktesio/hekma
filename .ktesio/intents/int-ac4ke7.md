+++
id = "int-ac4ke7"
kind = "intent"
title = "Liveness and the unresponsive failure — declared liveness moves running → failed (cause unresponsive)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-18-2-liveness-unresponsive.md#74de1117"
+++

Problem: A hung agent is indistinguishable from a healthy one. The reaper's poll only knows process liveness — an agent that is alive but wedged (deadlocked, stuck on a socket, looped without work) stays running forever, metering stalls, and nothing fails (epics.md Epic 18 preamble). The unix backend's own comments name the gap: "a heartbeat stops growing" is detectable, but only for SIGSTOP, and only implicitly.

Acceptance checks:
ac1: Given a running instance whose declared heartbeat file goes stale, the instance lands failed with cause Unresponsive naming the check, within max_age_ms + one reaper tick — never sooner than max_age_ms (the window is the contract).
ac2: Given a transient failure shorter than the window that then recovers, the instance stays running and the recovery is surfaced (diagnostic), not silent.
ac3: Given a paused instance, liveness is never evaluated (pinned by test), no matter how stale the signal.
ac4: Given an unresponsive failure, the Restart Policy applies exactly as for a crash: backoff, restart_count, crash-loop terminal at 5 consecutive.
ac5: Given a manifest with no [liveness], behavior is byte-identical to today (pinned).
ac6: Given handoff: the four house gates pass; coverage ≥ 95%; docs state the window semantics and the paused rule.

Status: review
Full text: _bmad-output/implementation-artifacts/spec-18-2-liveness-unresponsive.md
