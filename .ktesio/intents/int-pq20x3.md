+++
id = "int-pq20x3"
kind = "intent"
title = "Story 14.3: ACP usage acquisition — tiered, honest (D2, AMENDED: metering is critical)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 14: ACP Backend Support.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: The `acp` kind acquires REAL token usage tiered — `—` is the surfaced LAST RESORT, never the stance: (T1) parse the de-facto usage channels on the ACP stream — usage-bearing `session/update` chunks (Claude-adapter shapes carry Anthropic usage fields) and usage-update notifications (Gemini/ADK `usageMetadata` shapes), tolerant of absence and `_meta` extension shapes, tracking the draft "End-Turn Token Usage" RFD for standardization; (T2) the engine-observed loopback channel (3-4) where the agent honors a provider base-URL override; (T3) the optional stderr KTESIO_USAGE sentinel (cooperative agents — 14.5's mode). When NO tier yields usage, the Fleet/config surfaces show the honest `—` (METERING_SEED_CELL pattern) with a surfaced notice naming the gap and the tiers attempted — never fabricated counts, never silent absence (AD-8, AI-18). Config mapping (env/args) and Memory Backing delivery unchanged; `--help`/notice honesty throughout. (line 1127)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1126)
