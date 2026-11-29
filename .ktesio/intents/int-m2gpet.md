+++
id = "int-m2gpet"
kind = "intent"
title = "Story 7.1: Drive every capability through the library alone"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As a Host, I want the full register→configure→cap→start→breach→pause→stop flow working with no CLI involved, So that embedding is real, not theoretical. (FR-31)

Part of Epic 7: Embed the Engine (Hosts).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a test host binary linking ktesio-engine only **When** it drives the full UJ-3 flow through the Embedding Interface **Then** every §4.1–4.9 capability used is reachable and behaviorally identical to the kt path (assertions shared between both test suites) **And** any capability found unreachable is closed in this story (line 736)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 728)
