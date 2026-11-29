+++
id = "int-dt31j5"
kind = "intent"
title = "Validate the contract against opencode on paper"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-6-5-validate-the-contract-against-opencode-on-paper.md#74d6f18b"
+++

Problem: The Adapter Contract (0.4.0) grew up alongside one real agent — Hermes — so before Story 6-6 freezes it as v1 there is no proof it isn't Hermes-shaped. FR-29 (epics.md Story 6.5, Islam's ruling: opencode.ai) requires a second real agent characterized from primary sources and mapped section-by-section against the contract, with unresolved axes surfaced as freeze risks.

Acceptance checks:
ac1: Given the mapping document, when reading any of the 8 TCK section ids, then each carries an explicit opencode disposition and none is omitted.
ac2: Given the characterization note, when checking any process-model claim, then it cites a primary-source URL at the pinned version with access date, and undetermined axes are listed OPEN rather than asserted.
ac3: Given the freeze-risk list, when Story 6-6 planning reads it, then every unresolved axis names the decision required — none silently absorbed.
ac4: Given any CP-6.5 entry, when read, then it follows the CP-6.1 format and proposes without applying.
ac5: Given the repo after the story, when diffing the story commit against its baseline, then crates/, docs/, scripts/, .github/ are untouched.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-6-5-validate-the-contract-against-opencode-on-paper.md
