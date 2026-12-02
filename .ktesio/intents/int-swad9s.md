+++
id = "int-swad9s"
kind = "intent"
title = "Deferred: The drain's whole bounded phase runs UNDER THE INSTANCE'S SUPERVISION LOCK"
created = "2026-12-02"
supersedes = ["int-w1dhej"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The drain's whole bounded phase runs UNDE... 6fada203#36350132"
+++

source_spec: spec-18-4-cooperative-pause-drain.md (review round 1, 2026-10-24 — item D1) summary: The drain's whole bounded phase runs UNDER THE INSTANCE'S SUPERVISION LOCK — step (a)'s command, step (b)'s idle/child wait, all of it — so OTHER instances' reaper-driven supervision (readiness probes, liveness checks, crash detection) pauses for up to the drain's bound while one drain waits (documented in the manifest docs, the readiness section's accepted-posture precedent). A3's child-poll inside the wait exists precisely BECAUSE of this hold: the ~250 ms reaper cannot poll the child for us from outside the lock, so the drain polls it directly. The rework — a wait that parks without holding the lock (a lock-free parked-drain state the reaper observes, or a supervisor-channel poll seam) — changes the supervisor's lock architecture, not a review patch. The current shape is honest about the trade and bounded by the drain's own three-tier bound. evidence: crates/hekma-engine/src/domain/supervisor/drain.rs (the wait loop polls self.backend.poll under the lock — the code comment names the defer); crates/hekma-engine/src/domain/supervisor/mod.rs (the supervision lock the reaper's per-instance work also takes). Trigger: a host co-hosting many instances reports supervision stalls (late probes/liveness windows) that correlate with long drains, or a future drain feature needs the reaper to act during the wait.

Deferred from: review round 1 of spec-18-4 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
