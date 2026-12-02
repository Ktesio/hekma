+++
id = "int-2meqkj"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-19: Metering ingestion"
created = "2026-12-02"
supersedes = ["int-xcr6f9"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-19: Metering ingestion/#7b502b33"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac59: FR-19: Metering ingestion — The Engine ingests usage per the Adapter's declared Metering Source: self-reported (Adapter forwards the Agent's own usage accounting) or engine-observed (the Adapter routes the Agent's model traffic through the Engine's Metering Proxy).
ac60: FR-19: The active Metering Source for each Agent Instance is visible in Fleet listing detail. (line 256)
ac61: FR-19: With self-reported, delayed batches reconcile the Usage Ledger without double-counting; with engine-observed, usage lands in the Usage Ledger within the flush bound of the call completing. (line 257)
ac62: FR-19: An Adapter with no viable Metering Source is rejected at registration with a clear diagnostic (metering is mandatory for governance honesty). [ASSUMPTION: metering mandatory — a no-metering escape hatch would hollow out the core promise; flagged for Islam.] (line 258)
ac63: FR-19: Amendment: (Amended 2026-10-30.) Metering at registration remains mandatory for supervised Agent Instances. wire and announced Runs, and supervised Runs whose traffic passes through the Metering Proxy, are metered there; supervised (no wire) Runs keep their Adapter's reports; observed Runs carry only the usage their own telemetry reports, labeled estimated. (line 260)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 253)
