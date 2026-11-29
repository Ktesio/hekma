+++
id = "int-yvtvcm"
kind = "intent"
title = "Story 7.3: Embed clean — no TTY, no prompts, blocking facade"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As a Host, I want the engine to run headless inside my process, So that embedding never fights my runtime. (FR-34)

Part of Epic 7: Embed the Engine (Hosts).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a no-TTY test harness **When** the full Story 7.1 flow runs **Then** zero interactive prompts occur and no global process state collides with the host's (AD-13) **And** the blocking() facade covers the full async API and is what kt itself uses (line 764)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 756)
