+++
id = "int-rg006a"
kind = "intent"
title = "Story 17.4: Export for ephemeral hosts — the outbox and log capture modes"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 17: Service Host.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: A global sequence across the transition, breach and usage families, pulled by cursor and acknowledged by the Host (AD-14 amendment); the per-family `resync_events` stays. (line 1212)
ac2: The state directory can be placed on a volume the Host chooses. (line 1214)
ac3: Log capture modes `full` (today's behaviour, the default), `metadata` and `off`, with `agent.log` rotation bounded like `output.log` (AD-12 amendment). A Host whose agent output may carry user content can keep it off disk. (line 1215)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1211)
