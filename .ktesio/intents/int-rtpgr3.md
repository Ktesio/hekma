+++
id = "int-rtpgr3"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-55: Process continuity across Service Host restarts"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-55: Process continuity across Service Host restarts/#893d8bf2"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac204: FR-55: Process continuity across Service Host restarts — In Handoff Mode, Runs survive the Service Host crashing, restarting or upgrading.
ac205: FR-55: In Handoff Mode, a supervised Run's process survives the Service Host's exit (a Shim per supervised process is the expected mechanism; architecture decides). With Handoff Mode off, SIGTERM drains and stops (FR-41), and after a cra... (line 625)
ac206: FR-55: In Handoff Mode, SIGTERM leaves Runs running; a restarted Service Host reattaches to every surviving process and shows the same Runs, Leases and holds it had before, with spend so far within FR-10's flush bound. (line 626)
ac207: FR-55: During a Handoff Mode restart, holds stay in place because a hold belongs to its Run, not to a connection: a held or in-flight call's connection may end with one retryable error that is recorded, and the retried call is held again... (line 627)
ac208: FR-55: After a kill -9 of the Service Host, the record of every hold survives; every held or in-flight call through the Metering Proxy ends with a retryable error to its client, recorded on its Run as ended by the crash once the Service ... (line 628)
ac209: FR-55: The docs state the service-manager settings Handoff Mode needs (e.g. not killing the whole process group), and the Service Host warns at start when it detects a setting that would take Runs down with it; where it cannot tell, it s... (line 629)
ac210: FR-55: Run records, budgets, Leases and holds survive a crash of the Service Host within FR-10's flush bound, at every Control Depth, whatever the mode. (line 630)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 622)
