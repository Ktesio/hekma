+++
id = "int-xvcmdb"
kind = "intent"
title = "Story 3.3: Turn a $/1M rate into an enforced dollar cap"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to supply input/output Rates and set a Cost Cap, So that a runaway agent pauses before it surprises my bill. (FR-20, FR-21; SM-2)

Part of Epic 3: Bound Tokens and Dollars (Cost Governance).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a Rate supplied for an instance **When** usage accrues **Then** the Usage Ledger derives dollars from metered tokens, historical dollars keep the Rate in force when consumed (no retroactive repricing), and changing the Rate re-prices future consumption only (line 511)
ac2: **Given** no Rate supplied **When** I use dollar features **Then** they are inert and say so, while token features work fully (line 514)
ac3: **Given** an integration test driving the mock agent past its Cost Cap **When** the cap is breached **Then** the Breach Action executes in 100% of runs with ledger-breach→lifecycle-action latency ≤ metering interval + 1s (line 517)

Status: done
Story file: _bmad-output/implementation-artifacts/3-3-turn-a-1m-rate-into-an-enforced-dollar-cap.md
Full text: _bmad-output/planning-artifacts/epics.md (line 503)
