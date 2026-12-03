+++
id = "int-qjfhhz"
kind = "intent"
title = "Deferred: No KillMode (systemd) or job breakaway (Windows) check, and no handoff_check on control.json or a..."
created = "2026-12-03"
supersedes = ["int-ntwyse"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@No KillMode (systemd) or job breakaway (W... 50473045#3c72dd20"
+++

source_spec: spec-24-2-handoff-mode-and-in-place-upgrades.md (T6: service-manager checks) summary: No KillMode (systemd) or job breakaway (Windows) check, and no handoff_check on control.json or a GET /v0/host. A manager that kills the whole cgroup takes the Shims down with the host. Partly resolved 2026-11-14 (phase 3): the systemd KillMode check and GET /v0/host are built. Still open: Windows job breakaway, launchd, and control.json carrying the check. evidence: crates/hekma-host/src/lib.rs. Trigger: the next 24-2 phase, before the default flip. resolved-in-part by story 24-2 (2026-12-01): the systemd KillMode check, the launchd AbandonProcessGroup check and the container PID 1 check run at start and GET /v0/host reads them (crates/hekma-host/src/service_manager.rs); Windows job breakaway, supervisord and control.json carrying the check remain. Trigger: the Windows Shim or a request for the control.json field.

Deferred from: From spec-24-2 (Handoff Mode and in-place upgrades) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
