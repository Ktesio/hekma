+++
id = "int-qarzzg"
kind = "intent"
title = "13.2: Renegotiate the contract on the legacy start fallback (epic-6 retro B1)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 13.2: Renegotiate the contract on the legacy start ...#57e68395"
+++

The launch-less/legacy snapshot fallback re-parses adapter.toml at start time without calling negotiate_contract_version, so a manifest edited to an incompatible contract_version after registration starts via the fallback, bypassing the 6-6 load gate. Fix: negotiate on the fallback re-parse (mapping to the existing fallback-incompatible error surface) + a bypass test (registered compatible, edited incompatible, start via fallback → refused). Resolution (2026-09-19): already closed by 7b1a70c2 (PR #172, 2026-09-07, retro item #2) — the fallback re-parse negotiates (adapter/mod.rs:338-352...

Part of: Epic 13: Engine Correctness & the Supervisor Module Boundary

Acceptance checks:
ac1: The launch-less/legacy snapshot fallback re-parses adapter.toml at start time without calling negotiate_contract_version, so a manifest edited to an incompatible contract_version after registration starts via the fallback, bypassing the ... (line 1076)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1075)
