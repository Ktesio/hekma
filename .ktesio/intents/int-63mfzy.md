+++
id = "int-63mfzy"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-9: Crash detection & Restart Policy"
created = "2026-12-02"
supersedes = ["int-c09wje"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-9: Crash detection & Restart Policy/#56b30e67"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac29: FR-9: Crash detection & Restart Policy — The Engine detects an Agent Instance exiting outside a requested stop, marks it failed with cause, and applies the Restart Policy.
ac30: FR-9: With on-failure, a crashed Agent Instance restarts with backoff and the restart count is visible; with never, it stays failed with the exit diagnostic. Backoff parameters are configurable with sane defaults. [ASSUMPTION: backoff defaults.] (line 181)
ac31: FR-9: Crash-looping is bounded: after N consecutive failures the Engine stops retrying and says why. [ASSUMPTION: N configurable, default 5.] (line 182)
ac32: FR-9: Amendment: (Amended 2026-09-30.) always is subsumed. Every exit the Engine did not request already restarts under on-failure. What services actually need is exit-code classes (restart-requested, clean) and a stable-window reset of the crash-loop counter — FR-42. (line 184)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 178)
