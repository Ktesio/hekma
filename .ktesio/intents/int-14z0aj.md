+++
id = "int-14z0aj"
kind = "intent"
title = "3.4: Observe usage when the agent can't report it"
created = "2026-12-01"
supersedes = ["int-hs3tkm"]
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-4-observe-usage-when-the-agent-cant-report-it.md#0ea36fb1"
+++

As an Operator, I want engine-observed metering for agents with no usage accounting, so that governance never depends on the agent's cooperation. (FR-19 engine-observed half)

Acceptance checks:
ac1: AC-A (verbatim — a loopback forward listener + base_url injection; observed usage lands within the flush bound). Given an adapter declaring engine-observed when the instance starts then the engine runs a loopback-only HTTP forward list... (line 26)
ac2: AC-B (verbatim — the listener binds loopback only and refuses external interfaces). And the listener binds loopback only and refuses external interfaces. This is the SECURITY invariant of this story (and why it is safe to intercept the... (line 30)
ac3: AC-C (verbatim — a manifest adapter with neither source viable remains rejected at registration). And a manifest adapter with neither source viable remains rejected at registration (regression guard on FR-19's hard line). This is a REG... (line 34)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-4-observe-usage-when-the-agent-cant-report-it.md
