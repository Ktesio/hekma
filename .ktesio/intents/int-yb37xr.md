+++
id = "int-yb37xr"
kind = "intent"
title = "Deferred: The store-and-forward relay (whole-body buffering, up to 64 MiB) and the single upstream per inst..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: sprint-change-proposal-2...~5#83f76c2b"
+++

source_spec: sprint-change-proposal-2026-09-30-hosted-platform-readiness.md (incremental SSE relay + multi-route upstreams) summary: The store-and-forward relay (whole-body buffering, up to 64 MiB) and the single upstream per instance stay; incremental SSE relay and multi-route upstreams are DEFERRED; trigger: a Host whose model path streams to the agent, or reaches more than one upstream. evidence: crates/hekma-engine/src/metering/listener.rs:147-162, 372-393

Deferred from: Deferred from: sprint-change-proposal-2026-09-30-hosted-platform-readiness (correct-course, Batch; approved 2026-09-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
