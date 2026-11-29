+++
id = "int-7djgrk"
kind = "intent"
title = "Story 6.4: Prove any adapter with the conformance test-kit"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an adapter author, I want a conformance kit that exercises every contract section against my adapter, So that "identical controls" is testable, not aspirational. (FR-27; SM-1 interim basis)

Part of Epic 6: First-Class Hermes and a Frozen Public Adapter Contract.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the ktesio-conformance TCK **When** run against the mock adapter **Then** it exercises lifecycle transitions (including crash), config mapping, both Metering Sources, memory attachment, interaction, and Capability Declaration edge cases (e.g. `pause: unsupported`), reporting per-capability compliance **And** the Hermes adapter passes all sections applicable to its declaration **And** the TCK runs as a cargo test harness any third-party adapter crate can invoke (line 682)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 674)
