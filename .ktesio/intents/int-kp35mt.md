+++
id = "int-kp35mt"
kind = "intent"
title = "8.2: Provision Skills to a managed agent"
created = "2026-11-29"
tags = ["bmad", "story"]
source = "_bmad-output/planning-artifacts/epics.md@Story 8.2: Provision Skills to a managed agent#c38dd89a"
+++

As an Operator, I want to add commit-locked Skills to an Agent Instance from git or local paths, So that my agent gets its "what it knows" reproducibly. (FR-35)

Part of: Epic 8: Provision Skills and Migrate Legacy Users

Acceptance checks:
ac1: Given a registered Agent Instance When I add a Skill by git source or local path Then it installs into the Agent Home, the Skill Set lockfile records source + exact commit, and re-provisioning from lock is byte-reproducible And the adapt... (line 828)

Full text: _bmad-output/planning-artifacts/epics.md (line 820)
