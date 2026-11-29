+++
id = "int-wvv3mg"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-35: Provision Skills to an Agent Instance"
created = "2026-11-29"
supersedes = ["int-vmp7be"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: The Skill Set lockfile in the Agent Home records source and commit for every Skill; re-provisioning from lock is byte-reproducible. (line 363)
ac2: The Adapter is informed of the Skill Set location so the Agent can consume it; where the Agent has a native skills convention, the Adapter maps to it. `[ASSUMPTION: mapping is the Adapter's job.]` (line 364)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
