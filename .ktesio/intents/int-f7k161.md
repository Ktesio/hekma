+++
id = "int-f7k161"
kind = "intent"
title = "Story 18.4: Cooperative pause commands and the drain verb"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 18: Service-Grade Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: A declared pause/resume command pair (e.g. a sentinel-writing CLI verb) drives pause and resume. It is still surfaced as best-effort when it only stops new work. (line 1255)
ac2: `drain` = stop new work (the pause command, if declared) → wait for idle, bounded → stop. The outcome records completed versus timed out, and no new lifecycle state is added. (line 1257)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1254)
