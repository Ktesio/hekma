+++
id = "int-y23t8j"
kind = "intent"
title = "Story 18.1: Readiness probes"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 18: Service-Grade Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Declared probes: an HTTP GET with an expected status, a file's age, or a log-line match — each with a timeout. (line 1237)
ac2: `starting → running` waits for the probe; a timeout lands the instance in `failed` with the probe named (AD-15 amendment). (line 1239)
ac3: Honest per-OS semantics where a probe kind needs them. (line 1241)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1236)
