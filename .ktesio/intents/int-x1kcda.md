+++
id = "int-x1kcda"
kind = "intent"
title = "8.4: Deprecate the legacy surface loudly and kindly — SUPERSEDED"
created = "2026-11-29"
tags = ["bmad", "story"]
source = "_bmad-output/planning-artifacts/epics.md@Story 8.4: Deprecate the legacy surface loudly and kindly...#01844919"
+++

As a legacy v0.5.0 user, I want working commands with clear notices and a published path, So that the pivot never strands me silently. (FR-37, FR-38 — superseded; see above)

Part of: Epic 8: Provision Skills and Migrate Legacy Users

Acceptance checks:
ac1: Given any legacy general-purpose skills command When invoked Then it works and emits exactly one deprecation notice per invocation to stderr (never stdout), naming the replacement, the migration doc, and the removal-target version And pi... (line 860)

Full text: _bmad-output/planning-artifacts/epics.md (line 850)
