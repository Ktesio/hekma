+++
id = "int-dqawfy"
kind = "intent"
title = "9.1: Remove the legacy skill-manager command surface, modules, and tests: Acceptance Criteria (2)"
created = "2026-12-02"
tags = ["bmad", "story", "status-in-progress", "part"]
source = "_bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md@Acceptance Criteria (2)/#446b78d8"
+++

Part of: 9.1: Remove the legacy skill-manager command surface, modules, and tests

Acceptance checks:
ac7: The two surface-asserting unit tests are kept green by trimming the removed entries only (identity rewrite is deferred to 9-2). test_cli_subcommands_exist and test_subcommand_help_includes_details_and_examples in main.rs currently assert the presence of the retired subcommands via runtime string lookups; they compile after the excision but fail at runtime. This story removes the now-invalid assertions/iteration entries (the retired command names), leaving only agent and self-update, so cargo test passes. This story does NOT add the new positive/negative identity assertions (e.g. asserting the retired names are *absent*, or iterating the new canonical surface) or repurpose these tests — that authoring is Story 9-2. (Rationale + the seam: Dev Notes → "The 9-1 ↔ 9-2 coupling".)
ac8: All nine CI gates green. cargo build --release, cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, cargo tarpaulin --fail-under 95 on src/ (prove ≥95% locally per the standing #101 practice; removing large untested handler surface should help but the remaining src/ must stay above the bar and green), the crate-visibility boundary job, cargo-semver-checks, the single-currency-formatter grep-lint, and the MSRV 1.96.1 build — all pass. No new #[cfg(unix/windows/target_os)] is introduced outside ktesio-engine::backends (this excision adds none).

Status: review
Full text: _bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md (line 48)
