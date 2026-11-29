+++
id = "int-n3yzx1"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-5: Start"
created = "2026-11-29"
supersedes = ["int-g1acbw"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: A successful start transitions `starting → running` and is visible in Fleet listing and events. (line 154)
ac2: A failed start lands in `failed` with the Adapter's diagnostic preserved and surfaced; no zombie process remains. (line 155)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
