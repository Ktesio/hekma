+++
id = "int-da4cy1"
kind = "intent"
title = "Story 18.2: Liveness and the unresponsive failure"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 18: Service-Grade Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Declared liveness: a heartbeat file's maximum age, or an HTTP check. (line 1244)
ac2: A failure moves `running → failed` with cause `unresponsive`, and the Restart Policy applies. (line 1245)
ac3: Liveness never probes a paused instance. (line 1246)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1243)
