+++
id = "int-7bn461"
kind = "intent"
title = "Story 4.3: Script against stable JSON and exit codes"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want `--json` on every read command and documented, stable exit codes, So that kt is automatable without the Embedding Interface. (FR-26)

Part of Epic 4: Talk To and Observe Any Agent Uniformly.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the read commands (fleet list, status, usage, effective-config, logs) **When** invoked with `--json` **Then** output serializes the same versioned serde structs the event stream uses (AD-14), each payload carrying `schema_version` **And** exit codes are documented and covered by compatibility tests that fail CI on unannounced change (schema-compatibility per PRD §7) (line 588)

Status: done
Story file: _bmad-output/implementation-artifacts/4-3-script-against-stable-json-and-exit-codes.md
Full text: _bmad-output/planning-artifacts/epics.md (line 580)
