+++
id = "int-p4v02p"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-6: Stop"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-6: Stop/#03105232"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac18: FR-6: Stop — The Operator can stop a running/paused Agent Instance; the Engine requests graceful shutdown via the Adapter and escalates to forced termination after a timeout.
ac19: FR-6: Graceful window elapses → forced termination occurs and is recorded as such in the Agent Instance's log. Default window 30s, configurable. [ASSUMPTION: default.] (line 160)
ac20: FR-6: After stop, no process belonging to the Agent Instance survives (verified cross-platform). (line 161)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 157)
