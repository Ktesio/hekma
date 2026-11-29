+++
id = "int-fwgm63"
kind = "intent"
title = "Story 8.2: Provision Skills to a managed agent"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to add commit-locked Skills to an Agent Instance from git or local paths, So that my agent gets its "what it knows" reproducibly. (FR-35)

Part of Epic 8: Provision Skills and Migrate Legacy Users.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a registered Agent Instance **When** I add a Skill by git source or local path **Then** it installs into the Agent Home, the Skill Set lockfile records source + exact commit, and re-provisioning from lock is byte-reproducible **And** the adapter is informed of the Skill Set location, mapping to the agent's native skills convention where one exists (line 828)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 820)
