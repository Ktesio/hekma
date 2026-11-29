+++
id = "int-acs3tf"
kind = "intent"
title = "`hekma serve` — the long-running host"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-17-2-hekma-serve-the-long-running-host.md#b46b21e6"
+++

Problem: Hekma supervises only for a command's lifetime (no crash detection, enforcement, or event delivery between commands; lib.rs:147-152), and an engine-observed agent adopted after an engine restart holds a dead injected base_url (the AI-46 adoption strand, sprint-status.yaml:756-768). A Host needs a foreground process owning one Engine continuously: exactly one owner per state directory, a stable metering listen port, a minimal child environment, and a bounded shutdown that never SIGKILLs an agent early (FR-41, epics.md:1125-1133).

Acceptance checks:
ac1: Given a host serving a state directory, when a second hekma serve starts on that root, then it is refused naming the holder PID + remediation and exits nonzero without opening an Engine.
ac2: Given hekma serve with running instances, when SIGTERM arrives, then every instance stops within the bounded window, no agent is SIGKILLed by the host's exit before the window ends, and each outcome is surfaced.
ac3: Given a fixed metering.listen port, when the host restarts and an observed instance is adopted, then its base_url stays live against the re-bound listener; given the port is unset, behavior is byte-identical to today.
ac4: Given serve-mode spawn, a child's environment is exactly its declared keys; given plain hekma agent start, child env behavior is unchanged.
ac5: Given 17-2's diff, cargo tree -p hekma-host -e normal shows only hekma-engine + tokio trees, axum is absent workspace-wide, and the AD-2 gate is green as wired.
ac6: Given handoff, the four house gates pass with coverage ≥ 95%.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-17-2-hekma-serve-the-long-running-host.md
