+++
id = "int-9wgmkz"
kind = "intent"
title = "3.1: Meter self-reported usage into one durable ledger"
created = "2026-12-01"
supersedes = ["int-twqbxq"]
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md#e3151cf6"
+++

As an Operator, I want the engine to ingest the agent's own usage accounting into a per-instance Usage Ledger, so that consumption is tracked from day one. (FR-19 self-reported half)

Acceptance checks:
ac1: AC-A (verbatim — usage batches land append-only, one txn per event, no double-count). Given the mock adapter declaring self-reported and emitting usage batches when usage arrives (including a replayed batch) then UsageEvents land in th... (line 24)
ac2: AC-B (verbatim — a Run is starting→next terminal; per-run totals reflect it). And a Run is delimited exactly as the span from starting to the next terminal state, and per-run totals reflect it. Per AD-7's Run definition (verbatim: "t... (line 26)
ac3: AC-C (verbatim — the active Metering Source is visible in Fleet listing detail). And the active Metering Source is visible in Fleet listing detail. The Metering Source is ALREADY resolved at registration (FR-19 hard line, story 1-3) an... (line 28)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md
