+++
id = "int-n1dn9d"
kind = "intent"
title = "Story 8.5: Keep every install channel unbroken through the pivot"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: *(Acceptance criteria corrected 2026-07-14 — ratified re-scope, Story 9-3 Part B: the original "legacy commands still run (with notices) for the stated window" clause assumed Option B/C from the sprint-change-proposal; Epic 9 shipped Option A, a clean removal. Much of this story's substance is already satisfied as a side effect of Epic 9 — `self-update`/`install_channel.rs` were explicitly kept, and the 0.6.0 CHANGELOG/RELEASE_NOTES entries already state the removal. The remaining scope is the per-channel upgrade verification below.)* As a legacy v0.5.0 user, I want upgrades via crates.io, Homebrew, and the install scripts to keep working, So that `kt` remains the same tool I installed. (FR-39)

Part of Epic 8: Provision Skills and Migrate Legacy Users.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a v0.5.0 installation from each published channel **When** the user upgrades to the pivot release (0.6.0) **Then** a working `kt` results, presenting the agent-runner surface only (no legacy commands — Epic 9's clean removal, FR-37/38 as amended), with the removal clearly stated in that release's CHANGELOG/RELEASE_NOTES/README — verified per channel in release checks **And** the `kt` name, crates.io package, Homebrew tap, and install scripts all carry over unchanged (FR-39) (line 875)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 865)
