+++
id = "int-7gpjtc"
kind = "intent"
title = "Deferred: Per-tick liveness evaluation budget (D1)"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-2-liveness-unres...#8f7e0778"
+++

source_spec: spec-18-2-liveness-unresponsive.md (review round 1, 2026-10-24) summary: Per-tick liveness evaluation budget (D1) — each reaper pass evaluates every running instance's declared check with no per-pass cap, so a host co-hosting N liveness-declaring instances pays N checks per ~250 ms tick (an http-get check is a real loopback connection). A per-pass budget or round-robin (cap checks per pass, rotate the remainder across passes — windows are seconds-wide, a one-pass deferral is invisible) is deferred. evidence: crates/hekma-engine/src/domain/supervisor/reaper.rs — the livene...

Deferred from: Deferred from: review round 1 of spec-18-2 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
