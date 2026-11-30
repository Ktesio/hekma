+++
id = "int-b92aha"
kind = "intent"
title = "8.5: Keep every install channel unbroken through the pivot"
created = "2026-11-29"
tags = ["bmad", "story"]
source = "_bmad-output/planning-artifacts/epics.md@Story 8.5: Keep every install channel unbroken through th...#ef00fac4"
+++

*(Acceptance criteria corrected 2026-07-14 — ratified re-scope, Story 9-3 Part B: the original "legacy commands still run (with notices) for the stated window" clause assumed Option B/C from the sprint-change-proposal; Epic 9 shipped Option A, a clean removal. Much of this story's substance is already satisfied as a side effect of Epic 9 — self-update/install_channel.rs were explicitly kept, and the 0.6.0 CHANGELOG/RELEASE_NOTES entries already state the removal. The remaining scope is the per-channel upgrade verification below.)*

Part of: Epic 8: Provision Skills and Migrate Legacy Users

Acceptance checks:
ac1: Given a v0.5.0 installation from each published channel When the user upgrades to the pivot release (0.6.0) Then a working kt results, presenting the agent-runner surface only (no legacy commands — Epic 9's clean removal, FR-37/38 as a... (line 875)

Full text: _bmad-output/planning-artifacts/epics.md (line 865)
