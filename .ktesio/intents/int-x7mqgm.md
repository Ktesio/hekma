+++
id = "int-x7mqgm"
kind = "intent"
title = "Deferred: 21-6's hkset_ set tokens are minted and hashed by the host (ring), while Run Keys use the engine'..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...~6#8653242c"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: one shared token generator) summary: 21-6's hkset_ set tokens are minted and hashed by the host (ring), while Run Keys use the engine's credential::mint and std-only SHA-256. Two generators for two token families; folding the set token onto the engine's generator (and its no-fallback rule) is a host-auth change. evidence: crates/hekma-host/src/control/sets.rs, crates/hekma-engine/src/domain/credential.rs. Trigger: the next host-auth change.

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
