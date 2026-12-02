+++
id = "int-cvjymz"
kind = "intent"
title = "Static Linux release and the container recipe"
created = "2026-12-02"
supersedes = ["int-9q7s7g"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-17-5-static-linux-release-and-the-container-recipe.md#6a0ab8cd"
+++

Problem: Hekma's Linux release artifact is glibc-only x86_64 (.github/workflows/release.yml:20-22), so a Host cannot run it in a minimal container (scratch/distroless, no glibc) — the gap the proposal names row-for-row (sprint-change-proposal-2026-09-30-hosted-platform-readiness.md:52). And nothing in the docs tells a Host how to run the Service Host as a container supervisor: how the host relates to PID 1, how the drain ladder meets the runtime's stop grace, where the state directory goes, or that the meter stays cooperative inside a container (NFR-6).

Acceptance checks:
ac1: Given a v* tag push, the release build runs FIVE legs — the four existing plus x86_64-unknown-linux-musl — and the musl leg produces an archive hekma-<tag>-x86_64-unknown-linux-musl.tar.gz containing statically linked hekma, hkm, hekma-host (+ README/LICENSE), with a .sha256 beside it; a dynamic artifact fails the job.
ac2: Given the publish job, the musl archive and its sha256 appear on the draft release, in the aggregate checksums file, and as a row in the generated release-notes asset table; the Homebrew formula is unchanged and contains no musl reference.
ac3: Given the docs build, the new page compiles into the site (nav + collection), passes check_docs.py (no broken links, no planning provenance), and covers all four story bullets plus the recipe.
ac4: Given a reader following the recipe, the worked example is faithful to the shipped surfaces: hekma-host's exact flags (main.rs:170-197), the stop-window/grace mapping, the volume-backed --state-dir, and the NFR-6 caveat in plain words.
ac5: Given handoff: the four house gates + test_automation.py pass, the Cargo diff is empty (recorded in the PR), and the aarch64 deferral sits in deferred-work.md with a trigger.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-17-5-static-linux-release-and-the-container-recipe.md
