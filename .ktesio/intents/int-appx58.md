+++
id = "int-appx58"
kind = "intent"
title = "Story 8.4: Deprecate the legacy surface loudly and kindly — SUPERSEDED"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: > **Superseded by Epic 9 (2026-07-14, ratified re-scope, Story 9-3 Part B):** commits `42896b7`/`45d203e` removed the legacy skill-manager surface outright, with no shim layer and no in-tool deprecation-notice window. The removal is announced via the pivot release's CHANGELOG/RELEASE_NOTES/README instead (FR-37/FR-38 amended above). There is no legacy command left to attach a notice to. The story text below is kept as a record of the original plan, not as current work. As a legacy v0.5.0 user, I want working commands with clear notices and a published path, So that the pivot never strands me silently. (FR-37, FR-38 — superseded; see above)

Part of Epic 8: Provision Skills and Migrate Legacy Users.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** any legacy general-purpose skills command **When** invoked **Then** it works and emits exactly one deprecation notice per invocation to stderr (never stdout), naming the replacement, the migration doc, and the removal-target version **And** pivot release notes + README state the deprecation, the ≥90-day/one-minor window, and the replacement (NFR-7) (line 860)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 850)
