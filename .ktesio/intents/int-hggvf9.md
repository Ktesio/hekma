+++
id = "int-hggvf9"
kind = "intent"
title = "Fix 6 Windows-only CI failures in the legacy skill CLI (cross-platform PATH handling)"
created = "2026-12-02"
supersedes = ["int-9jdgc4"]
tags = ["bmad", "type-bugfix", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-fix-windows-path-cli.md#516bf1e5"
+++

Problem: Epic 1's PR #100 ran CI for the first time and 6 tests in the pre-existing legacy skill CLI fail ONLY on windows-latest (ubuntu + macOS pass). Root cause is cross-platform PATH handling: (a) relative paths stored in the manifest use the OS separator, so a Windows manifest stores \ instead of the portable /; (b) the name:url install-target parser and the local-path detector collide with Windows drive-letter colons and backslash-absolute paths; (c) four tests build JSON fixtures by string-interpolating a Path::display() value, and on Windows the embedded backslashes are invalid JSON ...

Acceptance checks:
ac1: Given the full local gate suite on macOS (cargo +1.96.1), when fmt / clippy -D warnings / test --workspace --all-targets / tarpaulin (fail-under 95) / check_docs.py / test_automation.py / check --workspace / OS-cfg grep / boundary run, then all pass with no regression.
ac2: Given a candidate skill at .agents/skills/local, when add_publish_candidate stores it, then the manifest path is exactly .agents/skills/local (forward slashes) — the byte-for-byte assertion the publish test makes, satisfied on every OS.
ac3: Given a local repo path as an install target, when parse_install_target classifies it, then it resolves to InstallTarget::Repo (never Named) even when the path contains a drive-letter colon or backslashes.
ac4: Given the whole change, when I grep the diff, then there is no new #[cfg(windows)] outside crates/ktesio-engine/src/backends/, and Cargo.lock is unchanged.

Status: in-review
Full text: _bmad-output/implementation-artifacts/spec-fix-windows-path-cli.md
