+++
id = "int-fsk35y"
kind = "intent"
title = "Deferred: Contributor docs still tell contributors to run bare cargo (fmt/clippy/test)"
created = "2026-12-08"
supersedes = ["int-aa36pa"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Contributor docs still tell contributors ... 3e4f70ea#437765aa"
+++

Contributor docs still tell contributors to run bare cargo (fmt/clippy/test). With the new rust-toolchain.toml, bare cargo resolves to the MSRV (1.96.1) locally for contributors without a RUSTUP_TOOLCHAIN override, while CI's fmt/clippy/test jobs now gate on latest stable (explicit +stable). This local-vs-CI toolchain skew is intentional but is not documented in the other contributor-facing files. Consider a one-line note (or a +stable reproduction hint) in: CONTRIBUTING.md (~L89-91), docs/contributing.md (~L15-24), AGENTS.md (~L14-16), .github/pull_request_template.md (~L7-9), docs/github-repository-audit-checklist.md (~L167-169), .agents/skills/kt-release/SKILL.md (~L58), and scripts/prepare_kt_release.py (~L244-246). docs/testing.md already documents the split; the rest do not. Low severity (surfaces as an occasional new-stable clippy/rustfmt CI nit, not a shipped bug). resolved: 2026-09-22 hardening batch (after docs/contributing.md + the PR template landed the note earlier) — CONTRIBUTING.md, the repository-audit checklist, and .agents/skills/kt-release/SKILL.md now carry the MSRV-vs-+stable note; the named scripts/prepare_kt_release.py path no longer exists (the script lives in the skill, whose reference was fixed to the full path).

Deferred from: From AI-17 (pin workspace toolchain to 1.96.1) — review, 2026-07-06
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
