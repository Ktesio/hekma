+++
id = "int-pf50z1"
kind = "intent"
title = "9.1: Remove the legacy skill-manager command surface, modules, and tests"
created = "2026-11-29"
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md#9e152a8d"
+++

As the Ktesio maintainer, I want the retired skill-manager commands and every module and test that exists only to serve them deleted from the kt crate, so that the binary carries only the agent runner (plus binary self-maintenance) and no dead skill-manager code.

Acceptance checks:
ac1: Command surface removed (enum + dispatch + after-help + module decls). crates/kt/src/main.rs no longer contains the Commands variants Init, Install, Search, Publish, Upgrade, List, Show, Doctor, or Uninstall (alias remove), nor the Publi... (line 36)
ac2: Legacy handler modules and support modules deleted; cli/mod.rs trimmed. The files crates/kt/src/cli/{init,install,search,publish,upgrade,list,show,doctor,uninstall}.rs are deleted, and the support modules crates/kt/src/{skills_sh,discove... (line 38)
ac3: error.rs trimmed to the agent + self-update families; AgentManifest* explicitly preserved. crates/kt/src/error.rs no longer defines the 18 skill-only error types: InitPathNotFound, ManifestNotFound, ManifestDuplicateName, ManifestInvalid... (line 40)
ac4: Legacy tests deleted; tests/helpers/mod.rs trimmed to the agent helpers; agent_cli.rs unchanged. crates/kt/tests/{adoption_cli,install_default,install_fallback,publish}.rs are deleted. crates/kt/tests/helpers/mod.rs retains only the agen... (line 42)
ac5: Cargo.toml dependencies pruned to what survives the excision; the self-update stack retained. crates/kt/Cargo.toml [dependencies] drops every crate left unused after the excision, verified by the compiler and cargo machete (and/or cargo ... (line 44)
ac6: Behavior preserved and the crate compiles + all tests green. kt agent … (register/remove/start/stop/pause/resume/list/show/config) and kt self-update behave exactly as before. The crate and its test targets compile, and cargo test --al... (line 46)
ac7: The two surface-asserting unit tests are kept green by trimming the removed entries only (identity rewrite is deferred to 9-2). test_cli_subcommands_exist and test_subcommand_help_includes_details_and_examples in main.rs currently assert... (line 48)
ac8: All nine CI gates green. cargo build --release, cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, cargo tarpaulin --fail-under 95 on src/ (prove ≥95% locally per the standing #101 practice; removin... (line 50)

Status: review
Full text: _bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md
