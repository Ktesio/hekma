+++
id = "int-4gbxty"
kind = "intent"
title = """Deferred: Fleet-drain wall clock — the review's finding 4 asked for parallel stop ladders ("total ≈ one..."""
created = "2026-12-02"
supersedes = ["int-cmbfxt"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Fleet-drain wall clock — the review's f... 813c4102#e207291e"
+++

source_spec: spec-17-2-hekma-serve-the-long-running-host.md (review round 1, 2026-10-19) summary: Fleet-drain wall clock — the review's finding 4 asked for parallel stop ladders ("total ≈ one window, not Σ"); the host now ISSUES all stops concurrently and joins them (the correct seam), but the engine's stop ladder runs under the supervisor mutex for its whole duration (graceful window included — Engine::stop locks, then supervisor.stop → backend.stop(handle, window) inside the lock), so escalated stops QUEUE: worst case Σ(window) over the fleet, past a 90 s service-manager budget at ten agents × 30 s. Making the ladders parallel means releasing the supervision lock during the window phase — the archived per-instance lock-model plan, an architecture decision (draft-then-ratify), never a review patch; the coarse two-mutex model was measured and re-ratified by the serve-shape scenario for its shape. evidence: crates/hekma-engine/src/engine.rs (Engine::stop's lock-then-ladder closure); crates/hekma-engine/src/domain/supervisor/lifecycle.rs (stop_inner → backend.stop(&mut handle, window) under &mut self); docs/testing.md serve-shape scenario (the ratified lock model); the host-side issue-all/join structure is in place (crates/hekma-host/src/drain.rs) and becomes parallel the moment the engine's stops do.

Deferred from: three-layer review of spec-17-2 (2026-10-19)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
