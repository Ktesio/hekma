+++
id = "int-a0xa2q"
kind = "intent"
title = "24.2: Handoff Mode and in-place upgrades (FR-55, FR-41, AD-20, AD-23, AD-26)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 24.2: Handoff Mode and in-place upgrades (FR-55, FR...#ac7758e3"
+++

SIGTERM in Handoff Mode releases Shims without stopping them; the next Service Host reattaches. In-place upgrade sequence: successor launched, predecessor flushes its writer, listening socket and host.lock handed over, state.db migrated, Shims reattached, then the predecessor exits. Holds belong to the Run: a held call may see one retryable error and is re-held. Service-manager checks (systemd KillMode, Windows breakaway) with an honest "unverified" state. Flips Handoff Mode to the default when the story's acceptance passes (PRD FR-55 gate).

Part of: Epic 24: Operability at Scale

Acceptance checks:
ac1: SIGTERM in Handoff Mode releases Shims without stopping them; the next Service Host reattaches. (line 1636)
ac2: In-place upgrade sequence: successor launched, predecessor flushes its writer, listening socket and host.lock handed over, state.db migrated, Shims reattached, then the predecessor exits. (line 1637)
ac3: Holds belong to the Run: a held call may see one retryable error and is re-held. (line 1639)
ac4: Service-manager checks (systemd KillMode, Windows breakaway) with an honest "unverified" state. (line 1640)
ac5: Flips Handoff Mode to the default when the story's acceptance passes (PRD FR-55 gate). (line 1641)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1635)
