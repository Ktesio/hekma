+++
id = "int-ph8v22"
kind = "intent"
title = "Story 7.2: Subscribe to engine events with stable schemas"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As a Host, I want ordered state/usage/breach/crash events per instance with versioned payloads, So that my platform UI reflects runtime truth without polling. (FR-33)

Part of Epic 7: Embed the Engine (Hosts).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a subscriber registered via the Embedding Interface **When** lifecycle transitions, usage updates, breaches, and crash/restarts occur **Then** events arrive in order per Agent Instance, each payload schema-validated and carrying `schema_version` (AD-14) **And** slow subscribers cannot stall supervision (bounded channel policy documented and tested) (line 751)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 743)
