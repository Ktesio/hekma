+++
id = "int-9v9c6t"
kind = "intent"
title = "Deferred: The probe wait holds the supervision lock for up to the declared timeout_ms, so every OTHER insta..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-1-readiness-prob...#1d3646b6"
+++

source_spec: spec-18-1-readiness-probes.md (review round 1, 2026-10-24) summary: The probe wait holds the supervision lock for up to the declared timeout_ms, so every OTHER instance's supervision (reaper passes, crash detection, restart execution) pauses while one instance's probe waits — the same accepted bounded-wait posture as the ACP handshake, and the declared budget caps the pause, but a multi-instance host starting an instance with a long probe budget freezes its co-hosted instances' supervision for that long. A lock-free wait (release the lock during the poll loop, or run the wait...

Deferred from: Deferred from: review round 1 of spec-18-1 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
