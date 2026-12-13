+++
id = "int-8wsapz"
kind = "intent"
title = "Prepare the v0.13.0 release: versions, CHANGELOG and release notes, docs, records"
created = "2026-12-13"
links = ["touches:int-9d39ax", "touches:dec-2ybqag"]
paths = ["Cargo.toml", "Cargo.lock", "CHANGELOG.md", "docs/RELEASE_NOTES.md", "README.md", "docs/release-process.md"]
tags = ["release", "hekma-terminal"]
source = "The terminal plan's release unit (R1), 2026-12-13"
+++

Goal: main is ready to tag `v0.13.0` (docs/release-process.md precondition 2): versions set and concrete, CHANGELOG and release notes current for everything shipping, and the docs that the tagged commit publishes (README is the `hekma` crate's crates.io page) say what 0.13.0 is. Nothing is published or tagged here; the coordinator does that after this merges, under the go the runbook's decision log records.

Acceptance checks:
ac1: Given the manifests, then the workspace version is 0.13.0, `hekma-engine` 0.13.0, `hekma-host` 0.2.0, the `[workspace.dependencies]` versions and Cargo.lock match, and `hekma-adapter-api` and `hekma-adapters-hermes` stay at 0.3.0 because `git diff v0.12.0 -- crates/<crate>` is empty for both (dec-2ybqag).
ac2: Given CHANGELOG.md, then a v0.13.0 banner names each crate's version and why, the terminal banners name hekma-engine 0.13.0 and hekma-host 0.2.0, and no banner claims what a later change in the release made untrue; the banners stay Unreleased until the step-5 flip, as the release-docs PR does not move them.
ac3: Given docs/RELEASE_NOTES.md, then a v0.13.0 banner carries "Before you upgrade" (D9): the human-output changes (tables, marks, meters, cards, the usage note, errors, help, agent logs, verb lines), `--json` and exit codes unchanged, the bare state word staying this release (D7), the colour precedence change, `X-Hekma-Passive` and the additive Control API, and the `top` feature.
ac4: Given README, docs/README.md, docs/runs.md, docs/embedding.md and docs/control-api.md, then they name 0.13.0 as current, `hekma top` as shipped (attach as planned), the engine pin as "0.13", and a 0.2.0 host in the version example; embedding.md's Availability and the banner retitles wait for step 5.
ac5: Given the records, then the terminal intents are done, story 21.7 is done with attach split out as int-bwz36w (on hold, D14), and the goal int-enj9yb is closed as int-9d39ax.
ac6: Given the gates, then fmt, clippy, `cargo +1.96.1 check --workspace`, check_docs.py, test_automation.py and `cargo package --list -p hekma-engine -p hekma-host` pass, and no `cargo publish` of any kind is run.

Status: in-progress
