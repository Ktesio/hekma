+++
id = "int-nhyhbn"
kind = "intent"
title = "24.1: One Shim per supervised process (AD-23)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 24.1: One Shim per supervised process (AD-23)#7113da47"
+++

hekma shim (internal, hidden) owning the process group / job, pipes, raw-log redirects and the output.log tailer; detached from the Service Host's session. A shim ProcessBackend: spawn, stop, pause, poll as RPCs; exit pushed; adopt reconnects. Socket access control (0700 dir, peer uid check, Windows DACL, per-Shim connection secret); protocol version in the first message. Spawn record committed before the child launches; adoption owner/lease columns renamed the ownership claim. Closes the recorded drift: Windows adopted-process stops, Unix vs Windows survival asymmetry, adopted handles with...

Part of: Epic 24: Operability at Scale

Acceptance checks:
ac1: hekma shim (internal, hidden) owning the process group / job, pipes, raw-log redirects and the output.log tailer; detached from the Service Host's session. (line 1625)
ac2: A shim ProcessBackend: spawn, stop, pause, poll as RPCs; exit pushed; adopt reconnects. (line 1627)
ac3: Socket access control (0700 dir, peer uid check, Windows DACL, per-Shim connection secret); protocol version in the first message. (line 1628)
ac4: Spawn record committed before the child launches; adoption owner/lease columns renamed the ownership claim. (line 1630)
ac5: Closes the recorded drift: Windows adopted-process stops, Unix vs Windows survival asymmetry, adopted handles without stdin. (line 1632)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1624)
