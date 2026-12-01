+++
id = "int-n4kqk9"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-58: Nodes and hub"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-58: Nodes and hub/#e2e28c89"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac220: FR-58: Nodes and hub — An Operator running Hekma on several machines can see and control every Run from one place.
ac221: FR-58: Every machine runs a Service Host as a Node; a Hub merges Node summaries into one listing and routes each verb to the Node that owns the Run. (line 652)
ac222: FR-58: Nodes roll up locally and the Hub never needs per-call records to list Runs. (line 653)
ac223: FR-58: Each Node authenticates to the Hub separately. An unreachable Node's Runs show as stale and keep running; each Node keeps enforcing its own Policies while partitioned; a verb routed to an unreachable Node fails with an error namin... (line 654)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 649)
