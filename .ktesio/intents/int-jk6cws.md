+++
id = "int-jk6cws"
kind = "intent"
title = "Deferred: A call that is released from a hold, then rerouted, and is still in flight when the host is kille..."
created = "2026-12-03"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A call that is released from a hold, then... 746a53ba#65d24831"
+++

source_spec: docs-port findings item 24 (two-pass review of the hold-mark fix) summary: A call that is released from a hold, then rerouted, and is still in flight when the host is killed closes as disposition: pass without hold_end: rerouted. The release clears the hold mark, and the reroute is never marked on the open-call row, so the crash close has nothing to record it from. The live close path is right; only the crash close of this sequence loses the reroute. evidence: crates/hekma-engine/src/store/calls_sqlite.rs (the open-row close), crates/hekma-engine/src/metering/proxy/forward.rs (clear_held before the reroute); documented in docs/hosting.md. Trigger: the next per-call record change; mark the reroute on the open row the way held_at is marked.

Deferred from: From the docs-port findings, Shim, Handoff and crash recovery (items 22–24) — review, 2026-12-02
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
