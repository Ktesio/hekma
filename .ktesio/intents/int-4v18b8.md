+++
id = "int-4v18b8"
kind = "intent"
title = "6.2: Run the real Hermes Agent under Ktesio lifecycle"
created = "2026-12-01"
supersedes = ["int-84q98n"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md#da79b531"
+++

As an Operator, I want to register, start, stop, and (per its declaration) pause the real NousResearch Hermes Agent, So that the flagship agent is governed like any other. (FR-28 lifecycle half)

Acceptance checks:
ac1: Given the ktesio-adapters-hermes native adapter with a per-OS Capability Declaration When I register and start a Hermes instance Then Hermes launches through its gateway model with unified config mapped to its native mechanism, transitio... (line 34)

Status: done (implementation PR #144 / 58d5a70; BMAD review pass complete 2026-08-30 — all gates green, findings triaged clean)
Full text: _bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md
