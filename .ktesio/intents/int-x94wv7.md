+++
id = "int-x94wv7"
kind = "intent"
title = "CI speed-up: one run per push, Rust skipped on docs-only changes, cached nextest and llvm-cov coverage"
created = "2026-12-01"
supersedes = ["int-5f74ds"]
paths = [".github/workflows/ci.yml", "docs/testing.md"]
tags = ["ci", "status-done"]
+++

Description: CI on Ktesio/hekma was the merge bottleneck on 2026-11-30 (a full run ~24 min idle, 50-90 min under load). Islam picked three fixes, shipped as three PRs in order; the merge queue and a runner-provider change were not picked.

Acceptance checks:
ac1: ci.yml no longer triggers on pull_request; push "**", schedule and workflow_dispatch remain, so every branch push still gets the full CI (AI-37/AI-54) and the required checks (fmt, clippy, test, build, docs, coverage) report on the PR head commit from the push run. docs/testing.md describes the triggers.
ac2: A push touching only .ktesio/**, _bmad-output/**, docs/** (outside what the docs job checks) or *.md finishes in about a minute: a changes job gates the heavy jobs, which skip their steps (never the job), so every required check still reports success. fmt and docs always run.
ac3: The test job restores a cached, sha256-verified cargo-nextest binary keyed on NEXTEST_VERSION and OS, with retry and backoff on a cache miss; coverage runs cargo-llvm-cov with nextest and keeps the >= 95% gate. AGENTS.md, docs/testing.md and every other mention of tarpaulin are updated.

Outcome: #487 dropped pull_request, #488 skips Rust steps on docs/records-only pushes, #491 caches a verified nextest and moves coverage to cargo-llvm-cov with nextest at >= 95% (95.64%). All three are merged on main (b83a0f3b, d3532400, 3a365c9d).
