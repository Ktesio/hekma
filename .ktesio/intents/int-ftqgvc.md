+++
id = "int-ftqgvc"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-11: Unified config model with precedence"
created = "2026-11-29"
supersedes = ["int-2xte54"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: The same key set at instance level overrides the same key at kind level in the effective config, every time. (line 201)
ac2: Config is validated at write time; unknown keys outside the pass-through namespace are rejected with the nearest valid key suggested. (line 202)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
