+++
id = "int-s2srk0"
kind = "intent"
title = "Deferred: Between-commands gap lines written to the raw agent.log BEFORE a logs --follow command starts rem..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-15-2-detached-conti...#76fa3b3a"
+++

source_spec: spec-15-2-detached-continuation.md (review round 1, 2026-10-16) summary: Between-commands gap lines written to the raw agent.log BEFORE a logs --follow command starts remain INVISIBLE on every surface — the follow loop's raw cursor primes at the CURRENT end (so the pre-existing raw backlog never streams), and the one-shot logs reads the attributed capture only. The backlog is reachable today only through the attributed generations a live tailer ever wrote. evidence: Spec 15-2 review round 1 triage (the round's one DEFERRED finding): the priming rule is deliberate (replaying t...

Deferred from: Deferred from: three-layer review of spec-15-2 (2026-10-16)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
