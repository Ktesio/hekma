+++
id = "int-cjqf2t"
kind = "intent"
title = "5.2: Delegate to native memory with an explicit boundary"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/5-2-delegate-to-native-memory-with-an-explicit-boundary.md#935ffcdb"
+++

As an Operator, I want a native backing that says plainly Ktesio only guarantees Agent Home persistence, so that I always know what is guaranteed versus delegated. (FR-16 native half, FR-17)

Acceptance checks:
ac1: delegation recorded and visible Given an instance with the native Memory Backing When I inspect effective config or backing status Then the delegation is recorded and visible: memory semantics belong to the agent; Ktesio guarantees only ... (line 22)
ac2: portability + stated boundary Given an Agent Home copied to another machine (documented portability procedure) When the instance runs there Then a filesystem backing travels with it and the agent runs with memory intact, and the guarante... (line 27)
ac3: DC-1 (native behavior = metadata + honesty, NOT a directory). Attaching MemoryBackingKind::Native must persist the row (the store path already accepts it end-to-end) but MUST NOT create <home>/memory. 5‑1 pinned this: a_native_backing_... (line 34)
ac4: DC-2 (status reports the guarantee level — extend, don't re-shape). MemoryBackingStatus { kind, dir, declared } (ports/memory_backing.rs) already exists and 5‑1 shaped it "for reuse by story 5-2's status/effective-config surface". Fo... (line 35)
ac5: DC-3 (CLI surface completes the noun group). kt agent memory attach <name> --kind native currently exits 2 ("This release accepts: --kind filesystem", cli/agent.rs memory_attach). Flip it to accept native (map to MemoryBackingKind::Nativ... (line 36)
ac6: DC-4 (no contract/config change). CONTRACT_VERSION stays "0.4.0"; no new unified-config key (a native backing injects NOTHING at start — the supervisor's memory_dir filter already keys off Filesystem); no [memory] manifest section (den... (line 37)
ac7: DC-5 (portability is documentation + proof-by-construction, not new machinery). AC2's mechanism ALREADY holds: an Agent Home is a plain relative-to-state_base tree (paths.rs layout doc), the backing row rides inside state.db, and filesys... (line 38)
ac8: DC-6 (boundary stated in command output — NFR-7). Attach confirmation for BOTH kinds names its guarantee level in one sentence: filesystem → managed-directory guarantee (exists, survives restarts byte-identically, travels with the ho... (line 39)
ac9: DC-7 (frozen contracts respected). No new exit codes (attach-native success → 0; guards → existing 4; unknown kind → 2 — the classifier arms from 5‑1 cover both diagnostics already). No #[cfg] gates outside backends/. No test s... (line 40)

Status: done (implemented 67f3be9, BMAD review passed 2026-08-24 with 2 doc patches 863e08b; 0 decision-needed, 2 defer)
Full text: _bmad-output/implementation-artifacts/5-2-delegate-to-native-memory-with-an-explicit-boundary.md
