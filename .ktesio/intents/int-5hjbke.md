+++
id = "int-5hjbke"
kind = "intent"
title = "Story 5.1: Attach a managed filesystem Memory Backing"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to attach an engine-managed `filesystem` Memory Backing to an agent with one command, So that agent memory persists under my control regardless of the agent's native story. (FR-15, FR-16 filesystem half)

Part of Epic 5: Wire Memory Consistently.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a registered, not-running Agent Instance **When** I attach a `filesystem` Memory Backing **Then** the engine creates the managed directory inside the Agent Home (path authority) and hands the backing descriptor to the adapter at next start (AD-11) **And** the same attach command sequence works identically on the mock adapter and a manifest adapter **And** attach/detach on a `running` instance is rejected (no hot-swap) (line 605)
ac2: **Given** stop/start cycles and engine restarts **When** the instance runs again **Then** the managed directory's contents survive byte-identically (line 610)

Status: done
Story file: _bmad-output/implementation-artifacts/5-1-attach-a-managed-filesystem-memory-backing.md
Full text: _bmad-output/planning-artifacts/epics.md (line 597)
