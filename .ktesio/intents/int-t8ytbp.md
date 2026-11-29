+++
id = "int-t8ytbp"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-59: Telemetry at Run scale"
created = "2026-11-29"
supersedes = ["int-dq9zj4"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Exported metrics carry Control Depth, the name of the Policy that supplied the limit a metric reports on (the default Policy's name when none did; metrics not tied to one limit carry no Policy attribute), and only the label keys on an Operator allow-list (empty by default) as attributes, never a run id. An allow-listed key whose distinct values exceed a configured cap folds further values into one overflow value and raises a diagnostic. Per-Run detail rides exemplars and traces. `[ASSUMPTION: cap placeholder.]` (line 661)
ac2: The change ships as the next version of FR-46's metrics exposition, under the §7 deprecation path. (line 662)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
