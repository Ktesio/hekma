+++
id = "int-yqtnds"
kind = "intent"
title = "Deferred: No KillMode (systemd) or job breakaway (Windows) check, and no handoff_check on control.json or a..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-2-handoff-mode-a...~2#5c4dcea6"
+++

source_spec: spec-24-2-handoff-mode-and-in-place-upgrades.md (T6: service-manager checks) summary: No KillMode (systemd) or job breakaway (Windows) check, and no handoff_check on control.json or a GET /v0/host. A manager that kills the whole cgroup takes the Shims down with the host. Partly resolved 2026-11-14 (phase 3): the systemd KillMode check and GET /v0/host are built. Still open: Windows job breakaway, launchd, and control.json carrying the check. evidence: crates/hekma-host/src/lib.rs. Trigger: the next 24-2 phase, before the default flip.

Deferred from: From spec-24-2 (Handoff Mode and in-place upgrades) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
