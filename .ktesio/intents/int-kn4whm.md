+++
id = "int-kn4whm"
kind = "intent"
title = "Story 19.1: Governance conformance vectors — FOUNDATION, runs first (D5, FR-44)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 19: Wire Governance for Hosts.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Versioned, checksummed JSON vectors — ledger state and ceilings in, decisions out — covering: - the `≥` threshold; - per-scope latches and re-arm; - token ceilings before dollar ceilings; - integer micro-dollar arithmetic; - round-half-up; - saturation; - no retroactive repricing. (line 1277)
ac2: They are generated from, and verified against, the evaluator in CI, and published so a non-Rust Host can pin them. (line 1285)
ac3: Small, and first: the Host's guard waits on them. (line 1287)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1276)
