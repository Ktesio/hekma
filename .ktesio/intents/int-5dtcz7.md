+++
id = "int-5dtcz7"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-6: Stop"
created = "2026-11-29"
supersedes = ["int-f1db4w"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Graceful window elapses → forced termination occurs and is recorded as such in the Agent Instance's log. Default window 30s, configurable. `[ASSUMPTION: default.]` (line 160)
ac2: After stop, no process belonging to the Agent Instance survives (verified cross-platform). (line 161)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
