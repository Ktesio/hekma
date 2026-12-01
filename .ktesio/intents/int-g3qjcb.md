+++
id = "int-g3qjcb"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-16: v1 Memory Backing set"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-16: v1 Memory Backing set/#62fa4c06"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac51: FR-16: v1 Memory Backing set — The Engine ships two Memory Backing kinds: filesystem (a managed directory inside the Agent Home) and native (explicit delegation to the Agent's own memory with Ktesio guaranteeing only persistence of the... (line 232)
ac52: FR-16: A filesystem Memory Backing survives stop/start and Engine restarts byte-identically. (line 235)
ac53: FR-16: Choosing native records in effective config that memory guarantees are delegated — visible to the Operator. (line 236)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 232)
