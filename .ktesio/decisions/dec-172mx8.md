+++
id = "dec-172mx8"
kind = "decision"
title = "hekma-host publishes to crates.io at 0.1.0 with v0.12.0 (owner ruling)"
created = "2026-12-12"
paths = ["crates/hekma-host/Cargo.toml", "docs/release-process.md", ".github/workflows/release.yml", "scripts/test_automation.py"]
tags = ["release", "crates-io"]
source = "Islam's answer to the v0.12.0 release-prep protocol question, 2026-12-12"
+++

Decision (owner ruling, 2026-12-12): Islam answered the v0.12.0 release-prep protocol question in direct response: "Publish hekma-host 0.1.0" (and, for the second question, "Yes, publish hermes 0.3.0"). `hekma-host` drops `publish = false` and publishes at 0.1.0, after `hekma-engine` 0.12.0 and before the tag (runbook step 3h). Its version stays its own line, not the workspace release train.

Why: the `hekma` CLI depends on `hekma-host` normally (added after v0.11.0 for `hekma serve`). crates.io refuses a crate whose normal dependencies are unpublished, so with the host held the tag workflow's `cargo publish -p hekma` fails; that publish runs first in the workflow's publish job, so the tag would build binaries but leave no GitHub Release, no Homebrew update and no release-docs PR. A local `cargo package` of all five crates, with the host's flag removed, verified.

Supersedes the hold set by decision 17-2 (the host stayed unpublished until the release story decided). Follow-through in the same change: the release.yml exact-version guard covers `hekma-host`; the test_automation.py publish pin lists it as publishable while `hekma-conformance` keeps its flag; the runbook's ordered commands gain the step; the decision log records the go.

Options not taken: shipping the CLI to crates.io without `hekma-host` (a code change; an optional feature does not help, since cargo still requires the dependency to be published).
