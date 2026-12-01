+++
id = "int-p9k4af"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-3: Unregister / remove"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-3: Unregister / remove/#a4793906"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac9: FR-3: Unregister / remove — The Operator can remove an Agent Instance, with an explicit choice about whether the Agent Home is retained or deleted.
ac10: FR-3: Removal of a running Agent Instance requires stop-first or an explicit --force acknowledgment. [ASSUMPTION: force semantics.] (line 138)
ac11: FR-3: After removal with deletion, no orphan processes and no orphan Agent Home remain. (line 139)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 135)
