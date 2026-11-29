+++
id = "int-4g186c"
kind = "intent"
title = "Story 4.1: Send input to any running agent with one command"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to send text input uniformly, with honest failure when an agent can't receive it, So that interacting doesn't require per-agent knowledge. (FR-24)

Part of Epic 4: Talk To and Observe Any Agent Uniformly.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a running instance on the mock adapter and on a manifest adapter (stdin channel per AD-12) **When** I send a text input **Then** the adapter routes it to the agent's native input channel and the same command works on both (line 560)
ac2: **Given** an adapter declaring `interaction: unsupported` **When** I send input **Then** the command fails fast quoting the Capability Declaration (line 563)

Status: done
Story file: _bmad-output/implementation-artifacts/4-1-send-input-to-any-running-agent-with-one-command.md
Full text: _bmad-output/planning-artifacts/epics.md (line 552)
