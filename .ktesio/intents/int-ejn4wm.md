+++
id = "int-ejn4wm"
kind = "intent"
title = "Story 5.2: Delegate to native memory with an explicit boundary"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want a `native` backing that says plainly Ktesio only guarantees Agent Home persistence, So that I always know what is guaranteed versus delegated. (FR-16 native half, FR-17)

Part of Epic 5: Wire Memory Consistently.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** an instance with the `native` Memory Backing **When** I inspect effective config or backing status **Then** the delegation is recorded and visible: memory semantics belong to the agent; Ktesio guarantees only Agent Home persistence (line 622)
ac2: **Given** an Agent Home copied to another machine (documented portability procedure) **When** the instance runs there **Then** a `filesystem` backing travels with it and the agent runs with memory intact, and the guarantees-vs-delegation boundary is stated in docs and command output (NFR-7) (line 625)

Status: done
Story file: _bmad-output/implementation-artifacts/5-2-delegate-to-native-memory-with-an-explicit-boundary.md
Full text: _bmad-output/planning-artifacts/epics.md (line 614)
