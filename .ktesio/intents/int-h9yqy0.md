+++
id = "int-h9yqy0"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-3: Unregister / remove"
created = "2026-11-29"
supersedes = ["int-9em4w0"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Removal of a `running` Agent Instance requires stop-first or an explicit `--force` acknowledgment. `[ASSUMPTION: force semantics.]` (line 138)
ac2: After removal with deletion, no orphan processes and no orphan Agent Home remain. (line 139)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
