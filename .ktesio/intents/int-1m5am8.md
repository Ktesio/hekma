+++
id = "int-1m5am8"
kind = "intent"
title = "Deferred: A read-only command's logs --follow decides ONCE, when it starts, whether to stream the raw agent..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-4-one-data-path-...~2#6fb97b25"
+++

source_spec: spec-21-4-one-data-path-owner.md (Design Notes: reads stay local) summary: A read-only command's logs --follow decides ONCE, when it starts, whether to stream the raw agent.log fallback: on when the Service Host holds no live attributed capture for that instance (/status live_capture), off when it does. If the host starts the instance while the follow runs, the fallback stays on and a line can show twice (raw and attributed) until the follow is restarted; if the host exits mid-follow, the raw lines stop until the follow is restarted. The in-process CLI re-checked its own engine...

Deferred from: Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
