+++
id = "int-b26zym"
kind = "intent"
title = 'Deferred: announce.md applied the "cannot reach the proxy" exception to an agent pause (it holds every open...'
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Doc slips about holds, agent pauses and p... 37fe2077#0cfd3487"
+++

Doc slips about holds, agent pauses and parent Runs. source_spec: docs-port findings item 27 (items 1, 2, 4, R2, R3) summary: announce.md applied the "cannot reach the proxy" exception to an agent pause (it holds every open Run inside the agent); commands.md and metering-proxy.md said a hold covers "every Run beneath" (it stops at an ended Run, and a Run that cannot reach the proxy is not held and is swept); runs.md's "Parent Runs" paragraph said a verb reaches children only through a Selector; runs.md and announce.md said a child ends when its parent ends (only inside an agent); announce.md said a paused Run's end frees its children (a paused agent's stop ends them); a dispositions.rs comment said a child starts held under any holding ancestor (only under a held parent). evidence: dispositions.rs hold_beneath, ops.rs cascade/open/close, snapshot.rs chain, runs_sqlite.rs OPEN_DESCENDANTS_SQL/REACHES_PROXY_SQL. resolved: docs and the comment corrected 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
