+++
id = "int-25a5g0"
kind = "intent"
title = "Story 14.5: Hermes-kind deprecation path (D7 — Islam's amendment, Hermes speaks ACP)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 14: ACP Backend Support.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: The bespoke `hermes` builtin (epic-6) is a special case of `acp`: Hermes Agent ships a first-class `hermes-acp` stdio entry point (listed on agentclientprotocol.com). Land the retirement path, not a hard removal: (a) the `acp` kind gains an OPTIONAL self-reported metering mode reading the KTESIO_USAGE sentinel from the shared stderr agent.log (hermes cooperates; D2's default stays unmetered), and the HERMES_HOME memory-delivery proof is re-established under the `acp` kind; (b) docs announce the deprecation — new registrations steer to `--kind acp`, the `hermes` kind keeps working, actual removal at a later MAJOR per the CLI-surface policy (no stranded instances, no silent metering loss); (c) real-hermes-over-acp verification joins 14.4's smoke matrix. (line 1157)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1156)
