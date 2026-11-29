+++
id = "int-yk97pf"
kind = "intent"
title = "4.3: Script against stable JSON and exit codes"
created = "2026-11-29"
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/4-3-script-against-stable-json-and-exit-codes.md#0c684620"
+++

As an Operator, I want --json on every read command and documented, stable exit codes, so that kt is automatable without the Embedding Interface. (FR-26)

Acceptance checks:
ac1: json on every read command, one versioned schema (AD-14) Given the read commands (fleet list, status, usage, effective-config, logs) When invoked with --json Then output serializes the same versioned serde structs the event stream uses (... (line 21)
ac2: documented, stable exit codes with a CI compatibility gate And exit codes are documented and covered by compatibility tests that fail CI on unannounced change (schema-compatibility per PRD §7)
ac3: DC-1 Every read-only kt command emits a machine-readable document under --json. The read-only commands are kt agent list (fleet list), kt agent show (status), kt agent usage (usage), kt agent config get (effective-config), and kt agent l... (line 31)
ac4: DC-2 Each --json payload carries a top-level schema_version and uses snake_case field names; the CLI reuses the engine's already-Serialize versioned structs rather than minting ad-hoc blobs (AD-14; SPINE conventions row line 160).
ac5: DC-3 --json output is pure machine-readable content on stdout and nothing else on stdout; every note, warning, rotation notice, and diagnostic goes to stderr (AD-12). Holds for both one-shot and --follow.
ac6: DC-4 No secret value ever appears in any --json output (AD-10; FR-14 — config get already masks unless --reveal).
ac7: DC-5 kt returns a documented, stable set of numeric exit codes. Success is 0; every documented failure condition maps to its documented code; the mapping is published in docs/commands.md.
ac8: DC-6 Compatibility tests assert (a) the exact serialized key-set and schema_version of every read-command --json document, and (b) that each documented condition yields its documented exit code. Any unannounced change to a wire shape, a ... (line 36)
ac9: DC-7 No adapter/manifest surface changes ⇒ CONTRACT_VERSION stays "0.4.0" and the (dormant) semver-check job stays green.

Status: review
Full text: _bmad-output/implementation-artifacts/4-3-script-against-stable-json-and-exit-codes.md
