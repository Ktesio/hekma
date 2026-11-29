+++
id = "int-ahcnrw"
kind = "intent"
title = "Story 9.1: Remove the legacy skill-manager command surface, modules, and tests"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As the Ktesio maintainer, I want the retired skill-manager commands and every module and test that exists only to serve them deleted from the `kt` crate, So that the binary carries only the agent runner (plus binary self-maintenance) and no dead skill-manager code.

Part of Epic 9: Retire the Legacy Skill-Manager CLI.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the current `kt` crate **When** the excision lands **Then** the `Commands` enum no longer contains `Init`, `Install`, `Search`, `Publish` (+ `PublishCommands`), `Upgrade`, `List`, `Show`, `Doctor`, or `Uninstall`/`remove`, and their dispatch arms and `*_AFTER_HELP` constants are gone **And** `cli/{init,install,search,publish,upgrade,list,show,doctor,uninstall}.rs` and the support modules `skills_sh.rs, discovery.rs, install_target.rs, manifest.rs, lockfile.rs, git.rs, skill.rs` are deleted, and `cli/mod.rs` no longer declares them **And** `error.rs` retains the `Agent*` family and `SelfUpdateFailed` but drops the skill-only variants (`Manifest*` for skills.json, `Lockfile*`, `Git*`, `Skill*`, `InstallInvalidFormat`, …) — the `AgentManifest*` adapter.toml variants are explicitly preserved **And** `crates/kt/tests/{adoption_cli,install_default,install_fallback,publish}.rs` are deleted and `tests/helpers/mod.rs` keeps only the agent helpers (`TestContext::new`, `run_kt_agent`, `run_kt_agent_with_env`, `KtRun`); `tests/agent_cli.rs` is unchanged (it has zero skill-manager references) **And** `Cargo.toml` `[dependencies]` are pruned to those still used after the excision (compiler + `cargo-machete`/`cargo-udeps` verified), while every dependency still used by the agent or `self-update` path is retained **And** `kt agent …` and `kt self-update` behave exactly as before, and all nine CI gates are green (build, fmt, clippy `-D warnings`, `test --all-targets`, tarpaulin `--fail-under 95` on `src/` proven locally per #101, crate-visibility, semver-check, currency grep-lint, MSRV 1.96.1) (line 894)

Status: done
Story file: _bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md
Full text: _bmad-output/planning-artifacts/epics.md (line 886)
