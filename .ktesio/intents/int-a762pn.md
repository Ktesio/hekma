+++
id = "int-a762pn"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-8: Defined state machine"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-8: Defined state machine/#a2a7ea97"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac26: FR-8: Defined state machine — All Lifecycle State transitions are defined, enumerable, and identical across Agents; invalid transitions are rejected uniformly.
ac27: FR-8: stop on a stopped Agent Instance and resume on a running one return the same error class for every Adapter. (line 175)
ac28: FR-8: Every transition is emitted as an event with prior state, new state, cause, and timestamp. (line 176)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 172)
