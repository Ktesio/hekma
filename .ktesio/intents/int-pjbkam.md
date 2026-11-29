+++
id = "int-pjbkam"
kind = "intent"
title = "Story 1.1: Restructure into the five-crate workspace without breaking the shipping CLI"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As the Ktesio maintainer, I want the repo restructured into the spine's Cargo workspace (ktesio-engine, ktesio-adapter-api, ktesio-adapters-hermes, ktesio-conformance, kt) with the existing CLI code living in the kt crate, So that every later story lands inside enforced boundaries while v0.5.0 behavior keeps shipping.

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the current single-crate repo **When** the workspace restructure lands **Then** `cargo build --release` produces a `kt` binary whose existing commands (init/search/install/publish/upgrade/list/show/doctor/uninstall/self-update) behave exactly as v0.5.0 (integration suite green) **And** the five workspace crates exist with `kt` depending only on `ktesio-engine`'s public API and `ktesio-adapter-api` types (AD-2) **And** CI adds crate-visibility + semver-check jobs for ktesio-engine and ktesio-adapter-api and keeps `cargo fmt --check`, clippy `-D warnings`, `cargo test --all-targets`, and `cargo tarpaulin --fail-under 95` green (NFR-3) **And** no NEW OS-conditional code exists outside `ktesio-engine::backends`, enforced by a CI grep gate; the two pre-existing v0.5.0 self-update files (`crates/kt/src/update_check.rs`, `crates/kt/src/cli/self_update.rs`) are explicitly grandfathered until epic 8 relocates/deprecates them (12 OS-conditional attributes as of 2026-07-02) (spine conventions; AC amended per code-review decision D3, ratified by Islam 2026-07-02) (line 302)

Status: done
Story file: _bmad-output/implementation-artifacts/1-1-restructure-into-the-five-crate-workspace-without-breaking-the-shipping-cli.md
Full text: _bmad-output/planning-artifacts/epics.md (line 294)
