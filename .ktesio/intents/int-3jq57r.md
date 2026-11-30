+++
id = "int-3jq57r"
kind = "intent"
title = "14.1: ACP transport core — the builtin acp kind (D1, D3, D6)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 14.1: ACP transport core — the builtin acp kind (...#4a49e222"
+++

Spawn the agent under existing supervision; run the ACP initialize handshake (pin the ACP version RANGE at the spec stage (docs claim v1; Hermes tracks 0.8.1–<1.0); negotiate the version at initialize, refusing unsupported ones with a surfaced, traffic-free error — the 6-6 shape transposed); advertise MINIMAL client capabilities (baseline only per D3 — no fs.*, no terminal, no elicitation; un-advertised capability requests get typed, surfaced refusals); session/new at start; send = a session/prompt turn; the session/update stream routes into the existing per-instance output log + even...

Part of: Epic 14: ACP Backend Support

Acceptance checks:
ac1: Spawn the agent under existing supervision; run the ACP initialize handshake (pin the ACP version RANGE at the spec stage (docs claim v1; Hermes tracks 0.8.1–<1.0); negotiate the version at initialize, refusing unsupported ones with a ... (line 1109)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1108)
