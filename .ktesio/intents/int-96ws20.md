+++
id = "int-96ws20"
kind = "intent"
title = "Story 6.5: Validate the contract against opencode on paper"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As the Ktesio maintainer, I want opencode's real structure characterized and mapped section-by-section against the Adapter Contract, So that the contract is proven non-Hermes-shaped before it freezes. (FR-29, Islam's ruling)

Part of Epic 6: First-Class Hermes and a Frozen Public Adapter Contract.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** opencode (opencode.ai) as the selected second agent **When** this story completes **Then** a characterization note records its actual session/TUI model, client/server split, provider config, and usage surface from primary sources, naming which structural-distance axes it covers vs Hermes and which the mock must cover **And** a conformance mapping document maps every contract section to opencode, with contract change proposals fed back **And** unresolved axes are explicitly listed as contract-freeze risks, not silently dropped (line 696)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 688)
