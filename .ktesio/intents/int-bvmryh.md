+++
id = "int-bvmryh"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-2: Isolated Agent Home"
created = "2026-11-29"
supersedes = ["int-dere3w"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Removing one Agent Instance leaves every other Agent Home byte-identical. (line 132)
ac2: Two Agent Instances of the same Agent kind hold disjoint Agent Homes and can run concurrently with different config. `[ASSUMPTION: concurrent same-kind instances supported.]` (line 133)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
