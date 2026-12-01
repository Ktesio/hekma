+++
id = "int-76x8d2"
kind = "intent"
title = "5.1: Attach a managed filesystem Memory Backing"
created = "2026-12-01"
supersedes = ["int-qcfq8d"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/5-1-attach-a-managed-filesystem-memory-backing.md#8ad90229"
+++

As an Operator, I want to attach an engine-managed filesystem Memory Backing to an Agent Instance with one command, so that agent memory persists under my control regardless of the agent's native memory story. (FR-15, FR-16 filesystem half)

Acceptance checks:
ac1: attach creates the managed directory under path authority and the descriptor reaches the adapter at start Given a registered, not-running Agent Instance When I attach a filesystem Memory Backing Then the engine creates the managed direct... (line 29)
ac2: adapter-kind parity And the same attach command sequence works identically on the mock adapter and a manifest adapter
ac3: no hot-swap And attach/detach on a running instance is rejected
ac4: byte-identical survival across stop/start AND engine restarts Given stop/start cycles and engine restarts When the instance runs again Then the managed directory's contents survive byte-identically

Status: done
Full text: _bmad-output/implementation-artifacts/5-1-attach-a-managed-filesystem-memory-backing.md
