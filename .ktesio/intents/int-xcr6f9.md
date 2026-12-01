+++
id = "int-xcr6f9"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-19: Metering ingestion"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-19: Metering ingestion/#5cc65d1a"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac59: FR-19: Metering ingestion — The Engine ingests usage per the Adapter's declared Metering Source: self-reported (Adapter forwards the Agent's own usage accounting) or engine-observed (the Adapter routes the Agent's model traffic through... (line 253)
ac60: FR-19: The active Metering Source for each Agent Instance is visible in Fleet listing detail. (line 256)
ac61: FR-19: With self-reported, delayed batches reconcile the Usage Ledger without double-counting; with engine-observed, usage lands in the Usage Ledger within the flush bound of the call completing. (line 257)
ac62: FR-19: An Adapter with no viable Metering Source is rejected at registration with a clear diagnostic (metering is mandatory for governance honesty). [ASSUMPTION: metering mandatory — a no-metering escape hatch would hollow out the core... (line 258)
ac63: FR-19: Amendment: (Amended 2026-10-30.) Metering at registration remains mandatory for supervised Agent Instances. wire and announced Runs, and supervised Runs whose traffic passes through the Metering Proxy, are metered there; supervise... (line 260)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 253)
