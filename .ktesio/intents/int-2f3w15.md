+++
id = "int-2f3w15"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-15: Attach / detach Memory Backing"
created = "2026-11-29"
supersedes = ["int-9s3spm"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Attach before start → the Adapter receives the Memory Backing descriptor at launch; detach requires the Agent Instance not `running`. `[ASSUMPTION: no hot-swap in v1.]` (line 229)
ac2: The same attach command sequence works identically on the reference Adapter and the mock second Adapter. (line 230)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
