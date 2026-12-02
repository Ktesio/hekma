+++
id = "int-3kwp8c"
kind = "intent"
title = "Deferred: Static aarch64 Linux release artifacts are DEFERRED"
created = "2026-12-02"
supersedes = ["int-rt8s8g"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Static aarch64 Linux release artifacts ar... 1b952121#4ecc772f"
+++

source_spec: spec-17-5-static-linux-release-and-the-container-recipe.md (static aarch64 Linux — musl AND glibc) summary: Static aarch64 Linux release artifacts are DEFERRED — the release matrix gains only the x86_64-unknown-linux-musl leg this story; there is no ARM Linux archive (musl or glibc) for a Host to download, and the musl recipe is x86_64-only. evidence: the spine's Deferred item (_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md:359, the static-aarch64 entry); the story bullet (_bmad-output/planning-artifacts/sprint-change-proposal-2026-09-30-hosted-platform-readiness.md:379, "aarch64 is deferred"); the release matrix (.github/workflows/release.yml:16-43 — the four existing legs plus this story's x86_64 musl leg, still no ARM leg). Trigger: the first Host runs ARM containers, or an ARM Linux release runner is available.

Deferred from: implementation of spec-17-5 (2026-10-20)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
