+++
id = "int-mkd0s2"
kind = "intent"
title = "24.3: Crash recovery and registry completeness (FR-55, NFR-1, NFR-9)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 24.3: Crash recovery and registry completeness (FR-...#28bbc9db"
+++

kill -9 tests: holds, Leases and Run records survive within the flush bound; open calls close as crash on the next start; in-flight calls fail retryably. With Handoff Mode off, orphans are cleaned up and their Runs ended with the cause; with it on, they are adopted (NFR-1, NFR-9). SM-7's suite: no Run stopped, paused or blocked by anything NFR-9 does not list.

Part of: Epic 24: Operability at Scale

Acceptance checks:
ac1: kill -9 tests: holds, Leases and Run records survive within the flush bound; open calls close as crash on the next start; in-flight calls fail retryably. (line 1644)
ac2: With Handoff Mode off, orphans are cleaned up and their Runs ended with the cause; with it on, they are adopted (NFR-1, NFR-9). (line 1646)
ac3: SM-7's suite: no Run stopped, paused or blocked by anything NFR-9 does not list. (line 1648)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1643)
