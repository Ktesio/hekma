+++
id = "int-48cgaw"
kind = "intent"
title = "Deferred: Coverage CI job rebuilds cargo-tarpaulin on every fresh runner (no binary cache)"
created = "2026-12-08"
supersedes = ["int-rt2gj4"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Coverage CI job rebuilds cargo-tarpaulin ... f2534aa5#efbd31fe"
+++

Coverage CI job rebuilds cargo-tarpaulin on every fresh runner (no binary cache). Pre-existing (predates AI-17): the coverage job in .github/workflows/ci.yml runs an unguarded cargo install cargo-tarpaulin with no ~/.cargo/bin cache, so it recompiles tarpaulin (~several minutes) every run. The semver job already added a ${{ runner.os }}-cargo-semver-checks-bin cache + command -v guard (AI-1); the coverage job could adopt the same pattern for symmetry and CI speed. resolved: the AI-23 coverage-cache work — the coverage job now has a dedicated cargo-tarpaulin-bin cache step (restore-keys seeded) plus the command -v guarded cargo +stable install (marker appended by the 2026-09-22 hardening batch; the fix shipped before the convention caught up).

Deferred from: From AI-17 (pin workspace toolchain to 1.96.1) — review, 2026-07-06
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
