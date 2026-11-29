+++
id = "int-s3b3sb"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-9: Crash detection & Restart Policy"
created = "2026-11-29"
supersedes = ["int-0fwxp7"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: With `on-failure`, a crashed Agent Instance restarts with backoff and the restart count is visible; with `never`, it stays `failed` with the exit diagnostic. Backoff parameters are configurable with sane defaults. `[ASSUMPTION: backoff defaults.]` (line 181)
ac2: Crash-looping is bounded: after N consecutive failures the Engine stops retrying and says why. `[ASSUMPTION: N configurable, default 5.]` (line 182)
ac3: Amendment: *(Amended 2026-09-30.)* `always` is subsumed. Every exit the Engine did not request already restarts under `on-failure`. What services actually need is exit-code classes (restart-requested, clean) and a stable-window reset of the crash-loop counter — FR-42. (line 184)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
