+++
id = "int-x9hg3k"
kind = "intent"
title = "Deferred: Not built yet: the mid-probe-wait starting-row arm (built in phase 3)"
created = "2026-12-03"
supersedes = ["int-hr3yns"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Not built yet 71c10494#d2e702dc"
+++

source_spec: spec-24-3-crash-recovery-and-registry-completeness.md (T3: the completeness reconcile) summary: Not built yet: the mid-probe-wait starting-row arm (built in phase 3); the Recovery summary event; the estate-wide R1–R8 invariant check (open calls closed once, holds, Leases, latches and tokens intact, no claim naming a dead engine).
The existing open-time reconciles still run. evidence: crates/hekma-engine/src/domain/supervisor/reaper.rs. Trigger: 24-3 phase 2. resolved-in-part by story 24-3 (2026-12-01): the Recovery summary event is built (EngineEvent::Recovery, Engine::commit_recovery, read over GET /v0/host); the estate-wide R1-R8 invariant check is not built as one check (the drills cover R1 and R2 only). Trigger: the full drill matrix.

Deferred from: From spec-24-3 (crash recovery and registry completeness) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
