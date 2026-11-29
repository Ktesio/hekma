+++
id = "int-hyn6z2"
kind = "intent"
title = "Story 17.2: `hekma serve` — the long-running host"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 17: Service Host.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: A foreground host that owns one Engine for its whole life, with a state-directory lock so exactly one owner exists. (line 1193)
ac2: A fixed `metering.listen` port option, which also closes the adoption strand. (line 1195)
ac3: A child environment allowlist: agents inherit only what is declared, not the host's whole environment. (line 1196)
ac4: SIGTERM drains then stops every instance within a bounded window, and the host never SIGKILLs an agent on its own exit before that window ends. (line 1198)
ac5: Operator-visible notices through the diagnostic sink. (line 1200)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1192)
