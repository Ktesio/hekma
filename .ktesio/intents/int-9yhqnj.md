+++
id = "int-9yhqnj"
kind = "intent"
title = "Deferred: Reverse conflict direction (filesystem requested over an attached native backing) was untested at..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Reverse conflict direction (filesyste...#24e6bd26"
+++

Reverse conflict direction (filesystem requested over an attached native backing) was untested at the REGISTRY layer only — one symmetric != comparison with no registry-level test; the CLI-level reverse was proven in story 5-1. Forward direction (native over filesystem) is covered at both layers. Candidate: a symmetry test with AI-63(b) work. resolved: story 11-3 (memory robustness batch) 2026-09-11 — attaching_filesystem_over_an_attached_native_backing_is_rejected_symmetrically in crates/ktesio-engine/src/domain/registry.rs pins the registry-level reverse conflict (MemoryBackingKindCon...

Deferred from: Deferred from: code review of 5-2-delegate-to-native-memory-with-an-explicit-boundary (2026-08-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
