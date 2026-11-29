+++
id = "int-2htbn8"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-10: State persistence across Engine restarts"
created = "2026-11-29"
supersedes = ["int-6sd0s5"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: After a machine reboot, Fleet listing shows every Agent Instance with accurate persisted state (running instances shown as `stopped`/`failed` per detection, not lost). (line 191)
ac2: Usage Ledger totals are durable — a crash of the Engine itself loses at most the last flush interval of usage data. `[ASSUMPTION: flush interval bound, default ≤5s of data.]` (line 192)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
