+++
id = "int-eynajs"
kind = "intent"
title = "3.3: Turn a $/1M rate into an enforced dollar cap"
created = "2026-12-01"
supersedes = ["int-636x9g"]
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-3-turn-a-1m-rate-into-an-enforced-dollar-cap.md#64be2048"
+++

As an Operator, I want to supply input/output Rates and set a Cost Cap, so that a runaway agent pauses before it surprises my bill. (FR-20, FR-21; SM-2)

Acceptance checks:
ac1: AC-A (verbatim — a Rate derives dollars; no retroactive repricing; a Rate change re-prices future only). Given a Rate supplied for an instance when usage accrues then the Usage Ledger derives dollars from metered tokens, historical dol... (line 24)
ac2: AC-B (verbatim — no Rate ⇒ dollar features inert and say so; token features work fully). Given no Rate supplied when I use dollar features then they are inert and say so, while token features work fully. Record the Decision precisely... (line 26)
ac3: AC-C (verbatim — the Breach Action executes in 100% of runs; latency ≤ metering interval + 1s). Given an integration test driving the mock agent past its Cost Cap when the cap is breached then the Breach Action executes in 100% of ru... (line 28)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-3-turn-a-1m-rate-into-an-enforced-dollar-cap.md
