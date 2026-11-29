+++
id = "int-tgzx00"
kind = "intent"
title = "Story 1.4: Start and stop any registered agent identically on all three OSes"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want `start` and `stop` to behave the same for every agent, So that lifecycle knowledge transfers across agents and platforms. (FR-5, FR-6, FR-8 core)

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a registered Agent Instance (mock or manifest) and the tokio-based supervision core (AD-13; exact tokio version pinned and recorded at adoption) **When** I start it **Then** the adapter launches it with the Agent Home's effective config applied, state transitions `registered→starting→running` per the data-driven transition table (AD-15), and each transition emits an event with prior state, new state, cause, timestamp **And** a failed launch lands in `failed` with the adapter's diagnostic preserved and no zombie process **When** I stop a running instance **Then** graceful shutdown is requested via the adapter and escalates to forced termination after the configurable window (default 30s), the escalation is recorded in the instance log, and no process of the instance survives — verified on Linux, macOS, and Windows (Unix process groups / Windows Job Objects per AD-4, NFR-2) **And** invalid transitions (e.g. stop on `stopped`) return the same error class for every adapter (FR-8) (line 352)

Status: done
Story file: _bmad-output/implementation-artifacts/1-4-start-and-stop-any-registered-agent-identically-on-all-three-oses.md
Full text: _bmad-output/planning-artifacts/epics.md (line 344)
