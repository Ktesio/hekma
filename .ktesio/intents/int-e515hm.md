+++
id = "int-e515hm"
kind = "intent"
title = "9.4 — NOT PURSUED (Option A chosen): Emit kind removal notices for retired commands"
created = "2026-11-29"
tags = ["bmad", "story"]
source = "_bmad-output/planning-artifacts/epics.md@Story 9.4 — NOT PURSUED (Option A chosen): Emit kind re...#33cbfefa"
+++

As a v0.5.0 user upgrading to the pivot, I want a clear one-line message when I run a retired command, So that I am told the tool became an agent runner and where to migrate, instead of a bare "unrecognized subcommand" error.

Part of: Epic 9: Retire the Legacy Skill-Manager CLI

Acceptance checks:
ac1: Given a retired command name (e.g. kt install) When it is invoked on the pivot release Then kt exits non-zero with exactly one stderr line naming the retirement, the replacement, the migration doc, and the removal version (hidden behavio... (line 946)

Full text: _bmad-output/planning-artifacts/epics.md (line 936)
