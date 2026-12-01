+++
id = "int-yca116"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-15: Attach / detach Memory Backing"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-15: Attach / detach Memory Backing/#db72cc3a"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac48: FR-15: Attach / detach Memory Backing — The Operator can attach one Memory Backing to an Agent Instance and detach it, through the same commands regardless of Agent.
ac49: FR-15: Attach before start → the Adapter receives the Memory Backing descriptor at launch; detach requires the Agent Instance not running. [ASSUMPTION: no hot-swap in v1.] (line 229)
ac50: FR-15: The same attach command sequence works identically on the reference Adapter and the mock second Adapter. (line 230)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 226)
