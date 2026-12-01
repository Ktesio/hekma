+++
id = "int-vt0qbk"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-10: State persistence across Engine restarts"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-10: State persistence across Engine restarts/#62e9ec25"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac33: FR-10: State persistence across Engine restarts — The Fleet's registrations, budgets, Usage Ledgers, and last-known Lifecycle States survive Engine/kt restarts and host machine reboots.
ac34: FR-10: After a machine reboot, Fleet listing shows every Agent Instance with accurate persisted state (running instances shown as stopped/failed per detection, not lost). (line 191)
ac35: FR-10: Usage Ledger totals are durable — a crash of the Engine itself loses at most the last flush interval of usage data. [ASSUMPTION: flush interval bound, default ≤5s of data.] (line 192)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 188)
