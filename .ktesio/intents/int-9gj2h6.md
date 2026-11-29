+++
id = "int-9gj2h6"
kind = "intent"
title = "Story 6.3: Govern and interact with Hermes end-to-end (UJ-1 for real)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want Hermes metered (self-reported), budgeted, capped, memory-wired, and interactive under the same commands, So that UJ-1 — cap Hermes before it surprises me — works on the real agent. (FR-28 completion)

Part of Epic 6: First-Class Hermes and a Frozen Public Adapter Contract.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a Hermes instance with a Rate and Cost Cap set **When** usage accrues past the cap in a controlled test **Then** self-reported usage lands in the Usage Ledger (batches reconciled without double-count), the Breach Action pauses the instance, and `kt` reports tokens + estimated dollars with honest labels **And** memory attach (filesystem + native) and input/output interaction work through the standard commands **And** the UJ-1 journey runs end-to-end as an integration test using only documented commands (line 668)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 660)
