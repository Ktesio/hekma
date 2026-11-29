+++
id = "int-d9s8ak"
kind = "intent"
title = "Story 3.4: Observe usage when the agent can't report it"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want engine-observed metering for agents with no usage accounting, So that governance never depends on the agent's cooperation. (FR-19 engine-observed half)

Part of Epic 3: Bound Tokens and Dollars (Cost Governance).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** an adapter declaring `engine-observed` **When** the instance starts **Then** the engine runs a loopback-only HTTP forward listener, the adapter injects it as the agent's OpenAI-compatible `base_url`, and usage fields parsed from responses land in the Usage Ledger within the flush bound of call completion (AD-7) **And** the listener binds loopback only and refuses external interfaces **And** a manifest adapter with neither source viable remains rejected at registration (regression guard on FR-19's hard line) (line 529)

Status: done
Story file: _bmad-output/implementation-artifacts/3-4-observe-usage-when-the-agent-cant-report-it.md
Full text: _bmad-output/planning-artifacts/epics.md (line 521)
