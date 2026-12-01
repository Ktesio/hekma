+++
id = "int-571q3y"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-25: Stream output & logs"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-25: Stream output & logs/#9e2260bf"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac78: FR-25: Stream output & logs — The Operator can attach to a running Agent Instance's output stream and read its retained logs after the fact, uniformly.
ac79: FR-25: Output emitted while detached is retained in the Agent Home (bounded retention, configurable) and readable later. [ASSUMPTION: retention bound default 10MB per instance.] (line 298)
ac80: FR-25: Log lines are timestamped and attributed (agent stdout / agent stderr / engine). (line 299)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 295)
