+++
id = "int-wqrsgw"
kind = "intent"
title = "Story 22.3: Scent-Check Modes (FR-53)"
created = "2026-11-30"
supersedes = ["int-25b4gs"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 22: Run Identity and Key Custody.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `off` / `shadow` / `enforce` per Policy; unscented calls are an Anomaly and an OTLP counter; `enforce` refuses with a typed response. (line 1550)
ac2: Decides PRD §13 Q9 (defaults per environment, redefined now that every CLI write routes through a Service Host) in the spec and records it in the default Policy, never overwriting a default Policy the Operator has edited (seeded `off` by 21.3). (line 1552)
ac3: A Caller can never lower the mode. (line 1555)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1549)
