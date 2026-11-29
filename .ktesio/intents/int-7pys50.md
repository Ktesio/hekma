+++
id = "int-7pys50"
kind = "intent"
title = "Story 4.2: Attach to live output and read retained logs"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to stream a running agent's output and read what it said while I was detached, So that observation is uniform and nothing is lost. (FR-25, NFR-5)

Part of Epic 4: Talk To and Observe Any Agent Uniformly.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a running instance emitting output while no one is attached **When** I later attach or read retained logs **Then** output captured to the Agent Home is readable, bounded by rotation (10MB × 3 per AD-12), and every line is timestamped and attributed (`agent-out` | `agent-err` | `engine`) **And** live attach streams both agent streams with the same attribution (line 575)

Status: done
Story file: _bmad-output/implementation-artifacts/4-2-attach-to-live-output-and-read-retained-logs.md
Full text: _bmad-output/planning-artifacts/epics.md (line 567)
