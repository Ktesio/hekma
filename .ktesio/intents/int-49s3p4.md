+++
id = "int-49s3p4"
kind = "intent"
title = "Deferred: Clock-step test harness (B2a)"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-2-liveness-unres...~2#0da97b93"
+++

source_spec: spec-18-2-liveness-unresponsive.md (review round 1, 2026-10-24) summary: Clock-step test harness (B2a) — the liveness window tests sleep real wall-clock time (windows of 250-2500 ms, several seconds per drill) and are exposed to scheduler jitter at their bounds; a virtual-clock harness (step the reaper's clock deterministically) would make them instant and jitter-proof. Needs a clock seam through Supervisor (an injected Instant-source), an architecture-adjacent change to the reaper's shape — not a review patch. evidence: crates/hekma-engine/tests/liveness.rs (the wall-clock...

Deferred from: Deferred from: review round 1 of spec-18-2 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
