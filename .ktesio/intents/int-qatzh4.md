+++
id = "int-qatzh4"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-55: Process continuity across Service Host restarts"
created = "2026-12-02"
supersedes = ["int-rtpgr3"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-55: Process continuity across Service Host restarts/#42bb125e"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac204: FR-55: Process continuity across Service Host restarts — In Handoff Mode, Runs survive the Service Host crashing, restarting or upgrading.
ac205: FR-55: In Handoff Mode, a supervised Run's process survives the Service Host's exit (a Shim per supervised process is the expected mechanism; architecture decides). With Handoff Mode off, SIGTERM drains and stops (FR-41), and after a crash the restarted Engine cleans orphaned processes up (NFR-1), ending their Runs with the cause recorded. (line 625)
ac206: FR-55: In Handoff Mode, SIGTERM leaves Runs running; a restarted Service Host reattaches to every surviving process and shows the same Runs, Leases and holds it had before, with spend so far within FR-10's flush bound. (line 626)
ac207: FR-55: During a Handoff Mode restart, holds stay in place because a hold belongs to its Run, not to a connection: a held or in-flight call's connection may end with one retryable error that is recorded, and the retried call is held again (or forwarded if the hold was released). Each Run sees at most one such error per restart. The Metering Proxy refuses no connection during an in-place upgrade or under a socket-activated service manager (systemd, launchd); under other service managers, connections are refused until the new Service Host binds, and clients see that as retryable. *(Amended 2026-10-30, ruled by Islam.)* In every case wire Runs keep their identity, and announced Runs keep their identity and Lease. (line 627)
ac208: FR-55: After a kill -9 of the Service Host, the record of every hold survives; every held or in-flight call through the Metering Proxy ends with a retryable error to its client, recorded on its Run as ended by the crash once the Service Host restarts. (line 628)
ac209: FR-55: The docs state the service-manager settings Handoff Mode needs (e.g. not killing the whole process group), and the Service Host warns at start when it detects a setting that would take Runs down with it; where it cannot tell, it says Handoff Mode is unverified there and how to check, and it never reports a handoff as successful for a Run whose process did not survive. (line 629)
ac210: FR-55: Run records, budgets, Leases and holds survive a crash of the Service Host within FR-10's flush bound, at every Control Depth, whatever the mode. (line 630)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 622)
