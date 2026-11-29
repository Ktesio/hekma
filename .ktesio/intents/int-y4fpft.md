+++
id = "int-y4fpft"
kind = "intent"
title = "Story 6.2: Run the real Hermes Agent under Ktesio lifecycle"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to register, start, stop, and (per its declaration) pause the real NousResearch Hermes Agent, So that the flagship agent is governed like any other. (FR-28 lifecycle half)

Part of Epic 6: First-Class Hermes and a Frozen Public Adapter Contract.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the ktesio-adapters-hermes native adapter with a per-OS Capability Declaration **When** I register and start a Hermes instance **Then** Hermes launches through its gateway model with unified config mapped to its native mechanism, transitions follow the standard state machine, and stop terminates the full process tree on all three OSes **And** every Epic 1 lifecycle AC (FR-4..FR-9 consequences) passes against the Hermes adapter, with declared best-effort capabilities explicitly surfaced **And** integration tests run sandboxed/recorded where network-bound (isolation strategy documented in the test module) (line 654)

Status: done
Story file: _bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md
Full text: _bmad-output/planning-artifacts/epics.md (line 646)
