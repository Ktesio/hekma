+++
id = "int-0fthtp"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-8: Defined state machine"
created = "2026-11-29"
supersedes = ["int-mjshxt"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: `stop` on a `stopped` Agent Instance and `resume` on a `running` one return the same error class for every Adapter. (line 175)
ac2: Every transition is emitted as an event with prior state, new state, cause, and timestamp. (line 176)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
