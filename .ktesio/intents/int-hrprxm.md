+++
id = "int-hrprxm"
kind = "intent"
title = "Story 17.3: Control API v0 (D3)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 17: Service Host.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: An HTTP/JSON projection of the public facade — lifecycle, config and budgets, fleet and status, usage, events — plus `drain` and the Task verbs once Epics 16 and 17 land. (line 1203)
ac2: Explicit bind; a bearer resolved through `SecretResolver`; no secret reveal and no raw agent output unless explicitly enabled. (line 1205)
ac3: Events over SSE, and pull by cursor. (line 1207)
ac4: Versioned and marked unstable (`0.x`) until a second Host validates it. (line 1208)
ac5: A conformance-style suite drives the whole API against the fake agents. (line 1209)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1202)
