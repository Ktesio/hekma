+++
id = "int-x97v0n"
kind = "intent"
title = "Deferred: The probe wait holds the supervision lock for up to the declared timeout_ms, so every OTHER insta..."
created = "2026-12-02"
supersedes = ["int-9v9c6t"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The probe wait holds the supervision lock... badace71#c535da12"
+++

source_spec: spec-18-1-readiness-probes.md (review round 1, 2026-10-24) summary: The probe wait holds the supervision lock for up to the declared timeout_ms, so every OTHER instance's supervision (reaper passes, crash detection, restart execution) pauses while one instance's probe waits — the same accepted bounded-wait posture as the ACP handshake, and the declared budget caps the pause, but a multi-instance host starting an instance with a long probe budget freezes its co-hosted instances' supervision for that long. A lock-free wait (release the lock during the poll loop, or run the wait off-path) is the fix. evidence: crates/hekma-engine/src/domain/supervisor/spawn.rs — the readiness-probe block runs run_probe synchronously inside the start path's &mut self scope; docs/manifest.md's [readiness] section now states the pause and advises short budgets for multi-instance hosts. Same architecture class as the 17-2 fleet-drain wall-clock deferral (parallel stop ladders need the lock model revisited) — an architecture decision (draft-then-ratify per AI-58), never a review patch. Trigger: a Host runs several agents and reports co-hosted supervision gaps during starts.

Deferred from: review round 1 of spec-18-1 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
