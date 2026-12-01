+++
id = "int-52y7ec"
kind = "intent"
title = "Story 22.5: An authenticated proxy beyond loopback (FR-51, AD-20, AD-26)"
created = "2026-12-01"
supersedes = ["int-yncbfd"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 22: Run Identity and Key Custody.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: TLS required for any non-loopback proxy bind; proxy-access credentials per endpoint binding (issued through `hekma binding`, shown once, hashed, swapped for the binding's custodied key, not a Scent-Check identity). (line 1565)
ac2: Port-squatting limit and the socket-activation recommendation in the docs. (line 1568)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1564)
