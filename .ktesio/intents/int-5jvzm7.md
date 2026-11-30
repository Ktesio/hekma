+++
id = "int-5jvzm7"
kind = "intent"
title = "14.4: Verification & docs"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 14.4: Verification & docs#d2ce508d"
+++

A fake ACP agent binary in hekma-conformance (scriptable JSON-RPC over stdio) drives the test matrix: handshake, prompt turn on the wire, update capture, cancel/stop, load/no-load adoption (14.2), un-advertised-capability refusal (D3), protocol-major refusal (D6). Real-agent smoke against gemini --acp when present (skip otherwise, surfaced). Docs: commands.md (the acp kind), supported-agents page, architecture AD-19 (spine; seed text in the proposal), adapter-contract scope sentence (builtins don't negotiate — B3), metering honesty note. Release-surface announcement per AI-55 (new kind, a...

Part of: Epic 14: ACP Backend Support

Acceptance checks:
ac1: A fake ACP agent binary in hekma-conformance (scriptable JSON-RPC over stdio) drives the test matrix: handshake, prompt turn on the wire, update capture, cancel/stop, load/no-load adoption (14.2), un-advertised-capability refusal (D3), p... (line 1166)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1165)
