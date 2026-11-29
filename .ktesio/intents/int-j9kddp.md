+++
id = "int-j9kddp"
kind = "intent"
title = "Story 12.2: Streaming usage parse (AI-47b)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 12: Durable Detach & the Production-Usable Observed Channel.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: The forward listener requests `stream_options.include_usage` on forwarded stream requests and parses the terminal SSE usage frame into the same `ParsedUsage` choke point (O(1) line-scanner; the injected `stream_options` documented as an upstream-visible modification); the observed_metering std-only upstream stub gains SSE cases. (line 1031)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1030)
