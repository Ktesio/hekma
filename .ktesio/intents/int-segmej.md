+++
id = "int-segmej"
kind = "intent"
title = "Deferred: A read-only command's logs --follow decides ONCE, when it starts, whether to stream the raw agent..."
created = "2026-12-02"
supersedes = ["int-1m5am8"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A read-only command's logs --follow decid... 31238faf#bb5eddbe"
+++

source_spec: spec-21-4-one-data-path-owner.md (Design Notes: reads stay local) summary: A read-only command's logs --follow decides ONCE, when it starts, whether to stream the raw agent.log fallback: on when the Service Host holds no live attributed capture for that instance (/status live_capture), off when it does. If the host starts the instance while the follow runs, the fallback stays on and a line can show twice (raw and attributed) until the follow is restarted; if the host exits mid-follow, the raw lines stop until the follow is restarted. The in-process CLI re-checked its own engine every poll, but that engine never held another command's tailer either, so the double-report case is not new. evidence: crates/hekma/src/cli/agent.rs (logs, host_holds_live_capture). Trigger: the 21.5 hekma ps supervision read — re-check the capture each poll (a cheap /status call) or stream through the host. re-deferred by story 21-5 (2026-11-12): hekma ps is a one-shot read with no polling, so the trigger did not fire. New trigger: story 21.7 (hekma top, the surface that polls).

Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
