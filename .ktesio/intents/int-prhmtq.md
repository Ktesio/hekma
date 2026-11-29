+++
id = "int-prhmtq"
kind = "intent"
title = "Story 7.4: Prove the boundary and publish the crates"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As a Host, I want ktesio-engine and ktesio-adapter-api on crates.io with kt proven to use only their public API, So that I can depend on what the CLI depends on. (FR-32; distribution convention)

Part of Epic 7: Embed the Engine (Hosts).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the CI boundary jobs from Story 1.1 **When** the release lands **Then** a build-level check proves kt uses only public engine API (violations fail CI) and cargo-semver-checks guards both crates **And** ktesio-engine + ktesio-adapter-api publish to crates.io with an embedding quickstart doc (host example compiles in CI) (line 777)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 769)
