+++
id = "dec-82f6qq"
kind = "decision"
title = "Change proposal: Hosted-Platform Readiness (the first production Host)"
created = "2026-11-29"
tags = ["bmad", "change-proposal", "status-approved"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-09-30-hosted-platform-readiness.md#792662ee"
+++

Status: APPROVED 2026-09-30 (Islam, Batch mode) — applied the same day; landed 2026-10-19

## Section 1 — Issue Summary
**Problem statement.** Hekma has closed all fourteen planned epics. Its production-grade items were
deliberately deferred until a real Host needed them: a long-running host mode (AI-20's option (a)),
the service/IPC delivery surface (PRD §13 Q6), readiness versus liveness (Adapter Contract post-v1),
reconciliation with provider actuals (AD-8's unused `reconciled` label), and per-window budgets. A
Host now needs them. It runs one third-party agent per single-tenant container, as a service
(an HTTP API server, scheduled work, messaging), and wants Hekma to supervise that agent there. Its
money enforcement lives at a choke point outside the container — the container's only egress — and
it wants that enforcement to share Hekma's decision semantics exactly.

**Issue type:** new strategic requirement (UJ-3 made real); nothing failed.

**Evidence — what the Host needs that Hekma does not have (cited in this repository):**

| Need | Today in Hekma | Evidence |
| --- | --- | --- |
| Supervision that outlives a command, driven by the Host over a local API | No daemon and no network or IPC API; a plain `start` supervises only for the command's lifetime; `--detach` leaves no crash detection, enforcement or events between commands | `README.md:163`; `docs/embedding.md:98-112`; spine Deferred "Service/IPC embedding transport" (`ARCHITECTURE-SPINE.md:273`) |
| A host process that owns the engine safely | The CLI crate is audited sync-only (no tokio, no `async`); dropping an `Engine` SIGKILLs attached agents; one engine per state dir with no lock | `crates/hekma-engine/tests/embed_clean.rs:1421+`; `docs/testing.md:153` |
| `running` only when the agent c...

Full text: _bmad-output/planning-artifacts/sprint-change-proposal-2026-09-30-hosted-platform-readiness.md
