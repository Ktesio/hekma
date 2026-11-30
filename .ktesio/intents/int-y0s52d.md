+++
id = "int-y0s52d"
kind = "intent"
title = "12.1: Detached start survives the CLI exit (AI-20, ratified option b)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 12.1: Detached start survives the CLI exit (AI-20, ...#fd1c6e5a"
+++

kt agent start --detach persists running and drops the handle WITHOUT the process-group kill — the agent survives the CLI exit and the next command adopts it through the existing AD-5 fingerprint path. Detach v1 REFUSES engine-observed instances with an explanatory error (their loopback listener dies with the command — the same loud strand as adoption); enforcement windows (no crash detection / budget enforcement / event delivery between commands) are documented honestly in --help + the stderr notice.

Part of: Epic 12: Durable Detach & the Production-Usable Observed Channel

Acceptance checks:
ac1: kt agent start --detach persists running and drops the handle WITHOUT the process-group kill — the agent survives the CLI exit and the next command adopts it through the existing AD-5 fingerprint path. Detach v1 REFUSES engine-observed... (line 1023)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1022)
