+++
id = "int-2xe0mp"
kind = "intent"
title = "Story 13.2: Renegotiate the contract on the legacy start fallback (epic-6 retro B1)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 13: Engine Correctness & the Supervisor Module Boundary.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: The launch-less/legacy snapshot fallback re-parses `adapter.toml` at start time without calling `negotiate_contract_version`, so a manifest edited to an incompatible `contract_version` after registration starts via the fallback, bypassing the 6-6 load gate. Fix: negotiate on the fallback re-parse (mapping to the existing fallback-incompatible error surface) + a bypass test (registered compatible, edited incompatible, start via fallback → refused). **Resolution (2026-09-19):** already closed by `7b1a70c2` (PR #172, 2026-09-07, retro item #2) — the fallback re-parse negotiates (`adapter/mod.rs:338-352`), surfaced as `LaunchResolveError::ContractIncompatible`, with the bypass tests (`resolve_start_launch_renegotiates_a_drifted_contract_major` / `..._still_accepts_same_major`) and the docs correction all landed there; verified at HEAD, no code change in epic-13. Tracker + retro item reconciled closed. (line 1076)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1075)
