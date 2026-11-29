+++
id = "int-961b4c"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-19: Metering ingestion"
created = "2026-11-29"
supersedes = ["int-rxcpsv"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: The active Metering Source for each Agent Instance is visible in Fleet listing detail. (line 256)
ac2: With `self-reported`, delayed batches reconcile the Usage Ledger without double-counting; with `engine-observed`, usage lands in the Usage Ledger within the flush bound of the call completing. (line 257)
ac3: An Adapter with no viable Metering Source is rejected at registration with a clear diagnostic (metering is mandatory for governance honesty). `[ASSUMPTION: metering mandatory — a no-metering escape hatch would hollow out the core promise; flagged for Islam.]` (line 258)
ac4: Amendment: *(Amended 2026-10-30.)* Metering at registration remains mandatory for supervised Agent Instances. `wire` and `announced` Runs, and supervised Runs whose traffic passes through the Metering Proxy, are metered there; `supervised (no wire)` Runs keep their Adapter's reports; `observed` Runs carry only the usage their own telemetry reports, labeled estimated. (line 260)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
