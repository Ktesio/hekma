+++
id = "int-s8h083"
kind = "intent"
title = "Readiness probes — declared readiness gates starting → running (Adapter Contract v1.1.0)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-18-1-readiness-probes.md#3d97d65c"
+++

Problem: A service agent is ready later than its process exists — it must bind a port, load models, or write a ready line before it can serve. Today starting → running fires when the process has merely survived a fixed 300 ms window (watch_startup, spawn.rs:980; READINESS_WINDOW, supervisor/mod.rs:98) — an agent that is alive but not yet ready is reported running, and one that never becomes ready stays running forever (epics.md Epic 18 preamble).

Acceptance checks:
ac1: Given a manifest declaring an HTTP probe against a fake that serves it, the instance reaches running only after the probe passes (the event order proves it: probe pass precedes starting → running).
ac2: Given a never-ready agent with a declared probe, the instance lands failed with the probe named in the status detail AND TransitionCause::ReadinessTimeout on the terminal event, within the declared timeout (never later).
ac3: Given an agent that EXITS during the probe wait, the existing crash path runs (crash cause, restart policy) — the probe never masks a death.
ac4: Given a manifest with NO probe, behavior is byte-identical to today (events, timings, exit codes — pinned by a test).
ac5: Given an engine built at contract 1.0.0 (simulated by the negotiation pin), a manifest declaring [readiness] is rejected with a diagnostic naming the section.
ac6: Given handoff: the four house gates pass; coverage ≥ 95%; docs + release surface state the v1.1.0 rule (AI-55).

Status: review
Full text: _bmad-output/implementation-artifacts/spec-18-1-readiness-probes.md
