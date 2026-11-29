+++
id = "dec-swdsqy"
kind = "decision"
title = "Architecture: AD-18 — The coarse two-mutex model is ratified; the per-instance successor is designed and ..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-18 — The coarse two-mutex model i...#c4ae739f"
+++

- **Binds:** every engine operation; AD-17 (retained verbatim — its bounded-work rule is this model's load-bearing discipline); NFR-1, NFR-4; resolves AI-63(b); discharges the AD-17 "MUST be decided before Epic 7" gate (moot on arrival: Epic 7 shipped 2026-09-14 without the incident the gate guarded against) and epic-5 retro item B5.
- **Prevents:** a lock-model rewrite being started on argument instead of measurement, and new load (per-call, per-Run) silently entering the coarse locks.
- **Decides:** the engine keeps the **coarse two-mutex model** — `Mutex<Registry>` + `Mutex<Supervisor>`, global serialization, race-safety by construction (AD-17's Rule). The per-instance serialization proposal (`_bmad-output/planning-artifacts/ai-63b-lock-model-decision-2026-08-27.md`: 4 candidates, 3-lens evaluation, 7-step staged migration) is **rejected-for-now and archived as the standing replacement plan — designed, not disproven.**
- **Evidence (ratified by Islam, 2026-09-19):** (1) story 7-5 measured coarse-model contention at ~0.7% per instance against NFR-4's 2% budget (40–170× headroom) — the proposal's own reopening clause is measurement-gated ("that measurement, not an argument, reopens this decision") and the measurement passed; (2) AI-20's 2026-09-15 ratification declined the daemon/persistent-engine-session concurrency that made per-instance locking an Epic-7 fitness requirement; (3) epics 7–12 shipped with no lock-class incident.
- **Accepted costs (bounded and disclosed, never silent):** AI-59's bounded 5s stdin-write stall — fleet-wide within one engine lifetime, and the CLI's one-engine-per-command shape isolates across commands; the ≤35s `KILL_CONFIRM_TIMEOUT` window; bounded-but-large filesystem work under the locks (Agent Home deletion). Agent ...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
