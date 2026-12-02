+++
id = "int-n3vss8"
kind = "intent"
title = "Deferred: Per-tick liveness evaluation budget (D1)"
created = "2026-12-02"
supersedes = ["int-7gpjtc"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Per-tick liveness evaluation budget (D1) 8ac94d0a#d0978fa0"
+++

source_spec: spec-18-2-liveness-unresponsive.md (review round 1, 2026-10-24) summary: Per-tick liveness evaluation budget (D1) — each reaper pass evaluates every running instance's declared check with no per-pass cap, so a host co-hosting N liveness-declaring instances pays N checks per ~250 ms tick (an http-get check is a real loopback connection). A per-pass budget or round-robin (cap checks per pass, rotate the remainder across passes — windows are seconds-wide, a one-pass deferral is invisible) is deferred. evidence: crates/hekma-engine/src/domain/supervisor/reaper.rs — the liveness arm iterates self.running unconditionally on every pass; docs/manifest.md's [liveness] section states the cost model honestly. Trigger: a Host co-hosts enough liveness-declaring instances that a pass's check fan-out is measurable.

Deferred from: review round 1 of spec-18-2 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
