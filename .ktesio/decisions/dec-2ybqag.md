+++
id = "dec-2ybqag"
kind = "decision"
title = "v0.13.0 versions: hekma 0.13.0, hekma-engine 0.13.0, hekma-host 0.2.0; adapter-api and adapters-hermes stay at 0.3.0"
created = "2026-12-13"
links = ["touches:int-9d39ax", "touches:dec-172mx8", "touches:dec-kznagh"]
paths = ["Cargo.toml", "crates/hekma-engine/Cargo.toml", "crates/hekma-host/Cargo.toml", "docs/release-process.md"]
tags = ["release", "crates-io"]
source = """The v0.13.0 release prep, 2026-12-13, under Islam's goal of 2026-12-12 ("Finally cut a release")"""
+++

Decision: v0.13.0 ships the terminal goal (int-9d39ax). The root `[workspace.package]` version, which the `hekma` CLI inherits, moves 0.12.0 → 0.13.0. `hekma-engine` moves 0.12.0 → 0.13.0 and `hekma-host` 0.1.0 → 0.2.0; both publish to crates.io before the tag (runbook steps 3 and 3h). `hekma-adapter-api` and `hekma-adapters-hermes` stay at 0.3.0 and do not publish; `hekma-conformance` keeps `publish = false`.

Why: the runbook's precondition 2 says any change under a crate's directory since its published version needs a new version, because crates.io never replaces one and the `hekma` CLI's publish would otherwise build against the old code. `git diff v0.12.0 -- crates/hekma-engine` and `-- crates/hekma-host` are not empty (engine: the reads behind the live views; host: the Control API additions marked "since 0.13.0"). `git diff v0.12.0 -- crates/hekma-adapter-api crates/hekma-adapters-hermes` is empty. The engine's change is additive for hosts (no public type changes shape, `state.db` keeps its schema), so a patch would satisfy Cargo's rules; it takes the minor so the engine line keeps pace with the release that ships its new surface, as 0.12.0 did. The host takes its own next minor: it gained routes and query words, and it depends on engine 0.13.0.

Human-readable output changes in this minor under D9 (dec-kznagh), announced in the release notes' "Before you upgrade"; `--json` documents and exit codes do not change. The in-repo semver baselines stay where they are (the KEEP decision in the runbook's decision log).

Options not taken: engine 0.12.1 (honest under Cargo's rules, but it would make an additive release look like a fix line); leaving `hekma-host` at 0.1.0 (the CLI on crates.io would build against old host code while the binaries carry the new).
