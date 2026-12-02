+++
id = "int-q2qd9e"
kind = "intent"
title = "Runs as first-class entities"
created = "2026-12-02"
supersedes = ["int-ey16j9"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-2-runs-as-first-class-entities.md#7dbba06f"
+++

Problem: The engine knows Agent Instances, not Runs. A run id is minted at every spawn, so a Restart Policy relaunch silently opens a new Run and per-run budgets, latches and the block fence reset on a crash; there is no Run row, no Run Status, no Anomaly, no labels, no parent/child Runs (the Host "Task" scope of the old 19.3), and nothing for the later data path (Run Keys, the shared proxy) to read without the engine locks. Every Epic 21–25 story addresses Runs by run id.

Acceptance checks:
ac1: Given a fresh engine, when a supervised instance starts, then exactly one runs row exists for it with depth supervised, wire_path true iff its metering source is engine-observed, status active, its id matches ^run_[0-9A-HJKMNP-TV-Z]{26}$, a run.created event precedes its running transition event on the bus, and its bound labels equal the instance's labels.* config (instance and kind layers; an invocation override binds nothing).
ac2: Given a running Run that crashes under on-failure, when the Restart Policy relaunches it, then the run id is unchanged, the Run goes active + failed Anomaly at the crash and loses the Anomaly at running, its per-run totals keep counting from before the crash, an already-latched per-run breach does not re-fire, and a per-run block fence is up on the relaunched listener.
ac3: Given a crash the Restart Policy will not relaunch (never or crash loop), then the Run is ended with the failed Anomaly and end cause naming the crash; given an operator stop, then the Run is ended without an Anomaly; given pause/resume, then the Run is held/active.
ac4: Given a supervised Run R, when a Host opens child C under R (facade, Control API or CLI) and grandchild G under C, then C and G are depth announced, carry R's instance id, and run(C) names parent R; opening under a missing or ended parent, past 8 levels, or with a directly set pause/stop/block is refused with a typed error naming the cause (the last naming the depth and the Metering Source); a second open with the same external id returns the same Run.
ac5: Given usage committed against G, then G's, C's and R's run rollups each include it, the instance rollup counts it once, and C's per-run token ceiling breaching records one warn breach on C with the breach Anomaly on C, while R's per-run ceiling breaching executes R's configured action on the process.
ac6: Given R with in-process children, when R is paused, then every non-ended in-process descendant is held with cause parent-paused; on resume they return to active (parent-resumed); on stop they are ended with cause parent-stopped; a closed child stays ended.
ac7: Given a Run whose wire path changes at relaunch or adoption, then its run id is kept and one run.depth-changed event is emitted.
ac8: Given a committed batch that changed any Run, then the published snapshot (before the caller is acked) holds every non-ended Run with its depth, status, Anomalies, parent and labels, and drops ended Runs.
ac9: Given a pre-v13 state dir with a live instance on legacy run id L and history ids H1, H2 in usage, breaches and latches, when the engine opens, then L is a supervised Run with its live status, H1 and H2 are ended Runs, every latch row references a Run, and the next start mints a ULID id.
ac10: Given the governance vectors, then a chain case kind pins ancestor ceilings (deepest level first, token before dollar within a level, per-level latches), vectors_version is 1.2.0, and the 1.1.0 cases are byte-identical.
ac11: Given the verb × depth fixture, then it equals the engine's verb_cell table for every verb and depth, and every cell marked tested passes its live probe.
ac12: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; AI-55 two-pass review done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-2-runs-as-first-class-entities.md
