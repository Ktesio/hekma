+++
id = "int-71f8g8"
kind = "intent"
title = "Story 9.2: Reposition the top-level `kt` identity to the agent runner"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want `kt --help`, `kt --version`, and the crate metadata to present Ktesio as the agent runner, So that the tool describes itself the way the README and `docs/` already do, with one canonical way to list/show the Fleet.

Part of Epic 9: Retire the Legacy Skill-Manager CLI.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the removals from Story 9.1 **When** identity repositioning lands **Then** the top-level clap `about` (`main.rs`) no longer says "Agentic skills package manager" and instead describes the agent runner, and `crates/kt/Cargo.toml` `description` + `keywords` match (no "skills"/"package-manager" framing) **And** `kt --help` lists only agent-runner-relevant top-level commands (`agent`, `self-update`) with no retired skill command present **And** top-level `kt list` / `kt show` are removed, making `kt agent list` / `kt agent show` the single canonical surface (matching `docs/commands.md`) — see the reconciliation decision in the proposal **And** the `main.rs` unit tests are rewritten: `test_cli_subcommands_exist` asserts the new surface (`agent`, `self-update` present; the nine retired names absent), `test_subcommand_help_includes_details_and_examples` iterates the surviving commands, and `test_cli_help_includes_license_and_repository`, `test_self_update_skips_passive_update_check`, and every `test_agent_*` test stay green **And** new `CHANGELOG.md` / `RELEASE_NOTES.md` entries state the retired commands and the removal version (FR-38 "removal at a stated version") — historical entries untouched (line 911)

Status: done
Story file: _bmad-output/implementation-artifacts/9-2-reposition-the-top-level-kt-identity-to-the-agent-runner.md
Full text: _bmad-output/planning-artifacts/epics.md (line 903)
