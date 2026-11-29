+++
id = "int-nbcmmf"
kind = "intent"
title = "Deferred: The lifecycle-command overrun kill is SINGLE-PID"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-4-cooperative-pa...~2#8fc44e4b"
+++

source_spec: spec-18-4-cooperative-pause-drain.md (review round 1, 2026-10-24 — item D2) summary: The lifecycle-command overrun kill is SINGLE-PID — run_bounded_command kills the direct child only (kill_and_reap_bounded → std::process::Child::kill, plus the KillOnDrop fire-and-forget guard), NOT the child's process group / job object (the STOP ladder's escalation is group-based; this seam is not). A pause command that spawns its own children and then overruns its cap leaves those GRANDCHILDREN orphaned and running after the kill — the engine reports the overrun honestly (with the bo...

Deferred from: Deferred from: review round 1 of spec-18-4 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
