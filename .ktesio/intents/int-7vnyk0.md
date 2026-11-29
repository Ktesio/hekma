+++
id = "int-7vnyk0"
kind = "intent"
title = "Story 12.1: Detached start survives the CLI exit (AI-20, ratified option b)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 12: Durable Detach & the Production-Usable Observed Channel.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `kt agent start --detach` persists `running` and drops the handle WITHOUT the process-group kill — the agent survives the CLI exit and the next command adopts it through the existing AD-5 fingerprint path. Detach v1 REFUSES engine-observed instances with an explanatory error (their loopback listener dies with the command — the same loud strand as adoption); enforcement windows (no crash detection / budget enforcement / event delivery between commands) are documented honestly in `--help` + the stderr notice. (line 1023)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1022)
