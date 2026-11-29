+++
id = "int-fx596z"
kind = "intent"
title = "Story 3.1: Meter self-reported usage into one durable ledger"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want the engine to ingest the agent's own usage accounting into a per-instance Usage Ledger, So that consumption is tracked from day one. (FR-19 self-reported half)

Part of Epic 3: Bound Tokens and Dollars (Cost Governance).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the mock adapter declaring `self-reported` and emitting usage batches **When** usage arrives (including a replayed batch) **Then** UsageEvents land in the append-only `usage_events` table with the minimum shape {instance id, run id, input tokens, output tokens, metering source, timestamp} (AD-7), one transaction per event, without double-counting **And** a Run is delimited exactly as the span from `starting` to the next terminal state, and per-run totals reflect it **And** the active Metering Source is visible in Fleet listing detail (line 483)

Status: done
Story file: _bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md
Full text: _bmad-output/planning-artifacts/epics.md (line 475)
