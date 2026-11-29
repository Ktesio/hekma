+++
id = "int-ww7sg7"
kind = "intent"
title = "Story 14.1: ACP transport core — the builtin `acp` kind (D1, D3, D6)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 14: ACP Backend Support.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Spawn the agent under existing supervision; run the ACP `initialize` handshake (pin the ACP version RANGE at the spec stage (docs claim v1; Hermes tracks 0.8.1–<1.0); negotiate the version at `initialize`, refusing unsupported ones with a surfaced, traffic-free error — the 6-6 shape transposed); advertise MINIMAL client capabilities (baseline only per D3 — no `fs.*`, no `terminal`, no `elicitation`; un-advertised capability requests get typed, surfaced refusals); `session/new` at start; `send` = a `session/prompt` turn; the `session/update` stream routes into the existing per-instance output log + events; stop = `session/cancel` then the engine's normal termination ladder; pause/resume via the existing process semantics (SIGSTOP parity unchanged). JSON-RPC framing is OS-uniform stdio (AD-4: no per-OS cfg outside `backends/`); the JSON-RPC dependency question settles under NFR-8's lean policy at the spec stage. (line 1109)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1108)
