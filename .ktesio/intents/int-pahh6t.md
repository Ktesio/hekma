+++
id = "int-pahh6t"
kind = "intent"
title = "Deferred: Contributor docs still tell contributors to run bare cargo (fmt/clippy/test)"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Contributor docs still tell contribut...#07a5312b"
+++

Contributor docs still tell contributors to run bare cargo (fmt/clippy/test). With the new rust-toolchain.toml, bare cargo resolves to the MSRV (1.96.1) locally for contributors without a RUSTUP_TOOLCHAIN override, while CI's fmt/clippy/test jobs now gate on latest stable (explicit +stable). This local-vs-CI toolchain skew is intentional but is not documented in the other contributor-facing files. Consider a one-line note (or a +stable reproduction hint) in: CONTRIBUTING.md (~L89-91), docs/contributing.md (~L15-24), AGENTS.md (~L14-16), .github/pull_request_template.md (~L7-9), docs/github-...

Deferred from: From AI-17 (pin workspace toolchain to 1.96.1) — review, 2026-07-06
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
