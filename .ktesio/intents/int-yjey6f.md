+++
id = "int-yjey6f"
kind = "intent"
title = "8.3: Manage each agent's Skill Set over time"
created = "2026-11-29"
tags = ["bmad", "story"]
source = "_bmad-output/planning-artifacts/epics.md@Story 8.3: Manage each agent's Skill Set over time#2ef0aa5e"
+++

As an Operator, I want per-instance list/upgrade/remove/integrity for Skills, So that Skill Sets stay healthy per agent. (FR-36)

Part of: Epic 8: Provision Skills and Migrate Legacy Users

Acceptance checks:
ac1: Given an instance with installed Skills When I list, upgrade (re-lock to newer commit), or remove a Skill Then the Skill Set and lockfile update consistently, scoped to that instance only And the integrity check detects a hand-modified i... (line 843)

Full text: _bmad-output/planning-artifacts/epics.md (line 835)
