+++
id = "int-tyfadf"
kind = "intent"
title = "Story 21.4: One data-path owner — the CLI routes through a local Service Host (FR-41, AD-20)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: When no Service Host runs, the first CLI command needing a write or the proxy auto-starts a loopback-only `hekma serve` in the background; every CLI write routes through the Control API; read-only commands open state.db read-only. (line 1473)
ac2: The credential resolver with the authority matrix replaces the single bearer compare (bearer class first; the other classes land with their stories). (line 1476)
ac3: A non-loopback Control API bind requires TLS and is refused at start without it. (line 1478)
ac4: Existing CLI behaviour and exit codes stay the same from the user's side; agents now outlive the terminal. (line 1479)
ac5: *(Readiness 2026-10-30.)* The spec lists the Control API routes added for each CLI write the frozen projection lacks (send, memory, restart policy). (line 1481)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1472)
