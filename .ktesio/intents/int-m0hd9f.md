+++
id = "int-m0hd9f"
kind = "intent"
title = "9.2: Reposition the top-level kt identity to the agent runner"
created = "2026-11-29"
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/9-2-reposition-the-top-level-kt-identity-to-the-agent-runner.md#86745784"
+++

As an Operator, I want kt --help, kt --version, and the crate metadata to present Ktesio as the agent runner, so that the tool describes itself the way the README and docs/ already do, with one canonical way to list and show the Fleet.

Acceptance checks:
ac1: Top-level clap identity rebranded (main.rs). The #[command(...)] about on struct Cli in crates/kt/src/main.rs (currently "Agentic skills package manager", the sole occurrence at L77) no longer contains the strings "Agentic", "skills pack... (line 39)
ac2: Crate metadata rebranded (crates/kt/Cargo.toml). description (currently "Agentic skills package manager", L8) is rewritten to an agent-runner sentence with no "skills"/"package-manager"/"package manager" framing; keywords (currently ["ag... (line 41)
ac3: One canonical Fleet surface: no top-level kt list/kt show (nor any retired command). kt --help lists exactly the two agent-runner-relevant top-level commands — agent and self-update — and no retired skill command (init, install, sear... (line 43)
ac4: The two surface unit tests are authored to the new identity; the rest stay green. In crates/kt/src/main.rs: test_cli_subcommands_exist asserts the new surface: find_subcommand("agent").is_some() and find_subcommand("self-update").is_some... (line 45)
ac5: Version bumped to 0.6.0. The pivoted release version is 0.6.0. Because crates/kt/Cargo.toml sets version.workspace = true, the bump is made once in the ROOT /Users/imagdy/dev/ktesio/Cargo.toml [workspace.package] — version = "0.5.0" ... (line 51)
ac6: New CHANGELOG.md + docs/RELEASE_NOTES.md entries state the retired commands and the removal version (FR-38). A new hand-authored ## v0.6.0 section is prepended (above the existing ## v0.5.0) to both /Users/imagdy/dev/ktesio/CHANGELOG.md ... (line 53)
ac7: The five now-dangling [workspace.dependencies] entries are deleted (folds in the 9-1 LOW cleanup). In the ROOT /Users/imagdy/dev/ktesio/Cargo.toml, delete the [workspace.dependencies] lines for indicatif (L65), walkdir (L73), regex (L74)... (line 55)
ac8: All nine CI gates green; no out-of-scope edits. With cargo +1.96.1: build --release, fmt --check, clippy --all-targets -- -D warnings, test --all-targets (all main.rs unit tests + agent_cli.rs green), tarpaulin --fail-under 95 on src/ (p... (line 57)

Status: review
Full text: _bmad-output/implementation-artifacts/9-2-reposition-the-top-level-kt-identity-to-the-agent-runner.md
