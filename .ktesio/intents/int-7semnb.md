+++
id = "int-7semnb"
kind = "intent"
title = "1.1: Restructure into the five-crate workspace without breaking the shipping CLI"
created = "2026-12-02"
supersedes = ["int-pz0s7c"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-1-restructure-into-the-five-crate-workspace-without-breaking-the-shipping-cli.md#b48fcad4"
+++

As the Ktesio maintainer, I want the repo restructured into the spine's Cargo workspace (ktesio-engine, ktesio-adapter-api, ktesio-adapters-hermes, ktesio-conformance, kt) with the existing CLI code living in the kt crate, so that every later story lands inside enforced boundaries while v0.5.0 behavior keeps shipping.

Acceptance checks:
ac1: Given the current single-crate repo, when the workspace restructure lands, then cargo build --release produces a kt binary whose existing commands (init/search/install/publish/upgrade/list/show/doctor/uninstall/self-update) behave exactly as v0.5.0 (integration suite green).
ac2: And the five workspace crates exist with kt depending only on ktesio-engine's public API and ktesio-adapter-api types (AD-2).
ac3: And CI adds crate-visibility + semver-check jobs for ktesio-engine and ktesio-adapter-api and keeps cargo fmt --check, clippy -D warnings, cargo test --all-targets, and cargo tarpaulin --fail-under 95 green (NFR-3).
ac4: And no NEW OS-conditional code exists outside ktesio-engine::backends, enforced by a CI grep gate; the two pre-existing v0.5.0 self-update files (crates/kt/src/update_check.rs, crates/kt/src/cli/self_update.rs) are explicitly grandfathered until epic 8 relocates/deprecates them (12 OS-conditional attributes as of 2026-07-02). (spine conventions; AC amended per code-review decision D3, ratified by Islam 2026-07-02)

Status: done
Full text: _bmad-output/implementation-artifacts/1-1-restructure-into-the-five-crate-workspace-without-breaking-the-shipping-cli.md
