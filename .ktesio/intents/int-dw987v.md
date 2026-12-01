+++
id = "int-dw987v"
kind = "intent"
title = "Story 24.1: One Shim per supervised process (AD-23)"
created = "2026-12-01"
supersedes = ["int-j4tews"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 24: Operability at Scale.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `hekma shim` (internal, hidden) owning the process group / job, pipes, raw-log redirects and the `output.log` tailer; detached from the Service Host's session. (line 1625)
ac2: A shim `ProcessBackend`: spawn, stop, pause, poll as RPCs; exit pushed; adopt reconnects. (line 1627)
ac3: Socket access control (0700 dir, peer uid check, Windows DACL, per-Shim connection secret); protocol version in the first message. (line 1628)
ac4: Spawn record committed before the child launches; adoption owner/lease columns renamed the ownership claim. (line 1630)
ac5: Closes the recorded drift: Windows adopted-process stops, Unix vs Windows survival asymmetry, adopted handles without stdin. (line 1632)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1624)
