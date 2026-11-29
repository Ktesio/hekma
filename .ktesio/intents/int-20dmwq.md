+++
id = "int-20dmwq"
kind = "intent"
title = "Story 2.3: Inspect the effective config with per-value provenance"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to see exactly what will apply on next start and where each value came from, So that config debugging is never guesswork. (FR-13)

Part of Epic 2: Configure Any Agent One Way.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** values set across multiple layers **When** I inspect the instance's effective config **Then** every rendered value names its source layer (default / kind / instance / override), and a persisted EffectiveConfig snapshot with the same provenance is written to the Agent Home at start (AD-9) **And** no secret-classified keys exist at this point in the epic; the masking requirement for effective-config output binds from the moment the secrets capability exists (FR-14) (line 452)

Status: done
Story file: _bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md
Full text: _bmad-output/planning-artifacts/epics.md (line 444)
