+++
id = "int-gd0qm6"
kind = "intent"
title = "Story 2.2: Map unified config to each agent's native mechanism"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want documented unified keys delivered into the agent's native config (files, env, flags) by its adapter, with agent-native extras under an explicit `agent.*` pass-through, So that I configure agents without learning per-agent formats. (FR-12)

Part of Epic 2: Configure Any Agent One Way.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a documented unified key (e.g. model selection) **When** the instance starts on the mock adapter and on a manifest adapter in tests **Then** the key lands in the agent's native mechanism per the adapter's mapping (line 437)
ac2: **Given** keys under `agent.*` **When** the instance starts **Then** they are delivered verbatim and rendered as unvalidated in effective-config output (line 440)

Status: done
Story file: _bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md
Full text: _bmad-output/planning-artifacts/epics.md (line 429)
