+++
id = "int-w0rt9k"
kind = "intent"
title = "4.3: Script against stable JSON and exit codes"
created = "2026-12-01"
supersedes = ["int-yk97pf"]
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/4-3-script-against-stable-json-and-exit-codes.md#2eb46e5f"
+++

As an Operator, I want --json on every read command and documented, stable exit codes, so that kt is automatable without the Embedding Interface. (FR-26)

Acceptance checks:
ac1: json on every read command, one versioned schema (AD-14) Given the read commands (fleet list, status, usage, effective-config, logs) When invoked with --json Then output serializes the same versioned serde structs the event stream uses (... (line 21)
ac2: documented, stable exit codes with a CI compatibility gate And exit codes are documented and covered by compatibility tests that fail CI on unannounced change (schema-compatibility per PRD §7)

Status: review
Full text: _bmad-output/implementation-artifacts/4-3-script-against-stable-json-and-exit-codes.md
