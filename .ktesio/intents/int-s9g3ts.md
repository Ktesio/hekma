+++
id = "int-s9g3ts"
kind = "intent"
title = "Story 8.3: Manage each agent's Skill Set over time"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want per-instance list/upgrade/remove/integrity for Skills, So that Skill Sets stay healthy per agent. (FR-36)

Part of Epic 8: Provision Skills and Migrate Legacy Users.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** an instance with installed Skills **When** I list, upgrade (re-lock to newer commit), or remove a Skill **Then** the Skill Set and lockfile update consistently, scoped to that instance only **And** the integrity check detects a hand-modified installed Skill and reports it with remediation, per instance (line 843)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 835)
