+++
id = "int-dkqc7s"
kind = "intent"
title = "22.5: An authenticated proxy beyond loopback (FR-51, AD-20, AD-26)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 22.5: An authenticated proxy beyond loopback (FR-51...#d50adbb7"
+++

TLS required for any non-loopback proxy bind; proxy-access credentials per endpoint binding (issued through hekma binding, shown once, hashed, swapped for the binding's custodied key, not a Scent-Check identity). Port-squatting limit and the socket-activation recommendation in the docs.

Part of: Epic 22: Run Identity and Key Custody

Acceptance checks:
ac1: TLS required for any non-loopback proxy bind; proxy-access credentials per endpoint binding (issued through hekma binding, shown once, hashed, swapped for the binding's custodied key, not a Scent-Check identity). (line 1565)
ac2: Port-squatting limit and the socket-activation recommendation in the docs. (line 1568)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1564)
