+++
id = "int-cmbfxt"
kind = "intent"
title = """Deferred: Fleet-drain wall clock — the review's finding 4 asked for parallel stop ladders ("total ≈ one..."""
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-17-2-hekma-serve-th...~2#0be3ab86"
+++

source_spec: spec-17-2-hekma-serve-the-long-running-host.md (review round 1, 2026-10-19) summary: Fleet-drain wall clock — the review's finding 4 asked for parallel stop ladders ("total ≈ one window, not Σ"); the host now ISSUES all stops concurrently and joins them (the correct seam), but the engine's stop ladder runs under the supervisor mutex for its whole duration (graceful window included — Engine::stop locks, then supervisor.stop → backend.stop(handle, window) inside the lock), so escalated stops QUEUE: worst case Σ(window) over the fleet, past a 90 s service-manager budget ...

Deferred from: Deferred from: three-layer review of spec-17-2 (2026-10-19)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
