+++
id = "int-9b6aha"
kind = "intent"
title = "2.3: Inspect the effective config with per-value provenance"
created = "2026-12-01"
supersedes = ["int-dsh0dk"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md#2b8ebc5d"
+++

As an Operator, I want to see exactly what will apply on next start and where each value came from, so that config debugging is never guesswork. (FR-13)

Acceptance checks:
ac1: AC-A (per-value provenance rendering + persisted snapshot at start). Given values set across multiple layers when I inspect the instance's effective config then every rendered value names its source layer (default / kind / instance / ove... (line 24)
ac2: AC-B (secrets masking seam — binds only from 2-4). And no secret-classified keys exist at this point in the epic; the masking requirement for effective-config output binds from the moment the secrets capability exists (FR-14 — story ... (line 26)

Status: done
Full text: _bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md
