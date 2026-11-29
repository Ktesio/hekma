+++
id = "int-w1dhej"
kind = "intent"
title = "Deferred: The drain's whole bounded phase runs UNDER THE INSTANCE'S SUPERVISION LOCK"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-4-cooperative-pa...#38fb287a"
+++

source_spec: spec-18-4-cooperative-pause-drain.md (review round 1, 2026-10-24 — item D1) summary: The drain's whole bounded phase runs UNDER THE INSTANCE'S SUPERVISION LOCK — step (a)'s command, step (b)'s idle/child wait, all of it — so OTHER instances' reaper-driven supervision (readiness probes, liveness checks, crash detection) pauses for up to the drain's bound while one drain waits (documented in the manifest docs, the readiness section's accepted-posture precedent). A3's child-poll inside the wait exists precisely BECAUSE of this hold: the ~250 ms reaper cannot poll the child f...

Deferred from: Deferred from: review round 1 of spec-18-4 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
