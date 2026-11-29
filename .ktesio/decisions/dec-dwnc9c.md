+++
id = "dec-dwnc9c"
kind = "decision"
title = "Architecture: AD-2 — Workspace shape and the public-API boundary"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-2 — Workspace shape and the publi...#b9c99ff2"
+++

- **Binds:** all; FR-31, FR-32, §7 (PRD)
- **Prevents:** `kt` reaching engine internals, and third-party adapter authors depending on the whole engine.
- **Rule:** Cargo workspace with exactly these publishable crates: `ktesio-engine` (lib; its public API *is* the Embedding Interface), `ktesio-adapter-api` (contract types/traits, independently semver'd), `ktesio-adapters-hermes`, `ktesio-conformance` (TCK + mock adapter), `kt` (bin). `kt` depends only on `ktesio-engine`'s public API (+ `ktesio-adapter-api` types). CI enforces: crate-visibility compilation + a semver-check job on `ktesio-engine` and `ktesio-adapter-api`.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
