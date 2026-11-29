+++
id = "int-mad583"
kind = "intent"
title = "8: Provision Skills and Migrate Legacy Users"
created = "2026-11-29"
links = ["depends_on:int-2zff05", "depends_on:int-fwgm63", "depends_on:int-s9g3ts", "depends_on:int-appx58", "depends_on:int-n1dn9d"]
supersedes = ["int-71g44t"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: Skills become agent-scoped; v0.5.0 users get a path, not a break.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (5 checks across 5 stories).

Stories:
- int-2zff05: Story 8.1: Build the skills-provisioning foundation in `ktesio-engine::skills`
- int-fwgm63: Story 8.2: Provision Skills to a managed agent
- int-s9g3ts: Story 8.3: Manage each agent's Skill Set over time
- int-appx58: Story 8.4: Deprecate the legacy surface loudly and kindly — SUPERSEDED
- int-n1dn9d: Story 8.5: Keep every install channel unbroken through the pivot

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 797)
