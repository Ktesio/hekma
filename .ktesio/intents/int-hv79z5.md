+++
id = "int-hv79z5"
kind = "intent"
title = "5.2: Delegate to native memory with an explicit boundary"
created = "2026-12-02"
supersedes = ["int-81hz8g"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/5-2-delegate-to-native-memory-with-an-explicit-boundary.md#b47a9141"
+++

As an Operator, I want a native backing that says plainly Ktesio only guarantees Agent Home persistence, so that I always know what is guaranteed versus delegated. (FR-16 native half, FR-17)

Acceptance checks:
ac1: delegation recorded and visible Given an instance with the native Memory Backing When I inspect effective config or backing status Then the delegation is recorded and visible: memory semantics belong to the agent; Ktesio guarantees only Agent Home persistence
ac2: portability + stated boundary Given an Agent Home copied to another machine (documented portability procedure) When the instance runs there Then a filesystem backing travels with it and the agent runs with memory intact, and the guarantees-vs-delegation boundary is stated in docs and command output (NFR-7)

Status: done (implemented 67f3be9, BMAD review passed 2026-08-24 with 2 doc patches 863e08b; 0 decision-needed, 2 defer)
Full text: _bmad-output/implementation-artifacts/5-2-delegate-to-native-memory-with-an-explicit-boundary.md
