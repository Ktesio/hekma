+++
id = "int-qpk4at"
kind = "intent"
title = "Story 24.2: Handoff Mode and in-place upgrades (FR-55, FR-41, AD-20, AD-23, AD-26)"
created = "2026-12-01"
supersedes = ["int-0y580c"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 24: Operability at Scale.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: SIGTERM in Handoff Mode releases Shims without stopping them; the next Service Host reattaches. (line 1636)
ac2: In-place upgrade sequence: successor launched, predecessor flushes its writer, listening socket and `host.lock` handed over, state.db migrated, Shims reattached, then the predecessor exits. (line 1637)
ac3: Holds belong to the Run: a held call may see one retryable error and is re-held. (line 1639)
ac4: Service-manager checks (systemd `KillMode`, Windows breakaway) with an honest "unverified" state. (line 1640)
ac5: Flips Handoff Mode to the default when the story's acceptance passes (PRD FR-55 gate). (line 1641)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1635)
