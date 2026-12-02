+++
id = "int-cyyncg"
kind = "intent"
title = "6.2: Run the real Hermes Agent under Ktesio lifecycle"
created = "2026-12-02"
supersedes = ["int-4v18b8"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md#9944aab7"
+++

As an Operator, I want to register, start, stop, and (per its declaration) pause the real NousResearch Hermes Agent, So that the flagship agent is governed like any other. (FR-28 lifecycle half)

Acceptance checks:
ac1: Given the ktesio-adapters-hermes native adapter with a per-OS Capability Declaration When I register and start a Hermes instance Then Hermes launches through its gateway model with unified config mapped to its native mechanism, transitions follow the standard state machine, and stop terminates the full process tree on all three OSes And every Epic 1 lifecycle AC (FR-4..FR-9 consequences) passes against the Hermes adapter, with declared best-effort capabilities explicitly surfaced And integration tests run sandboxed/recorded where network-bound (isolation strategy documented in the test module)

Status: done (implementation PR #144 / 58d5a70; BMAD review pass complete 2026-08-30 — all gates green, findings triaged clean)
Full text: _bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md
