+++
id = "int-gctn9q"
kind = "intent"
title = "Story 10.3: Event-bus resync helper + ratified subscriber-active budget"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 10: Consolidate & Harden the Embedding Surface.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: (a) Subscribe-with-backfill: on subscribe, backfill from the committed logs before live events — the crash-window at-most-once limitation becomes a one-call remedy, tested with a crash-window simulation. (b) Measure subscriber-active overhead in the perf harness and ratify a subscriber-active budget from the measurement. (line 975)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 974)
