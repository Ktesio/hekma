+++
id = "int-s148j1"
kind = "intent"
title = "Story 23.2: Self-announce, run identities and Leases (FR-52)"
created = "2026-11-30"
supersedes = ["int-p1tb4z"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 23: Attach and Wire Control.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Announce header (returns Run Key and refresh credential after publish), Run-scoped announce endpoint under the announce-scoped credential, and the identity → Run mapping that keeps one Run per identity across channels. (line 1595)
ac2: Leases and the `wire` inactivity window; the sweeper marks `silent` and `ended`; silence never stops a Run. (line 1598)
ac3: CrewAI and LangGraph helpers, documented as supported only once validated against real flows in CI. (line 1600)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1594)
