+++
id = "dec-3f4mkv"
kind = "decision"
title = "Architecture: AD-16 — Skills provisioning reuses the proven install/lock modules, scoped to the Agent Home"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-16 — Skills provisioning reuses t...#0c0d46a1"
+++

- **Binds:** FR-35..37
- **Prevents:** a second skills implementation diverging from the battle-tested one; legacy users breaking silently.
- **Rule:** `manifest.rs`/`lockfile.rs`/`git.rs`/`install_target.rs` logic relocates into `ktesio-engine::skills` (git stays shell-out — ADOPTED). A Skill Set is `skills.json` + `skills.lock` *inside the Agent Home*. Legacy project-scoped commands become shims over the same module and emit exactly one deprecation notice per invocation to stderr, through the removal window (PRD FR-38/39).
- **Correction (Epic 9, 2026-07-13/14 — ratified by Islam 2026-07-14):** Epic 9 removed the legacy skill-manager surface and every module this Rule planned to relocate (`manifest.rs`/`lockfile.rs`/`git.rs`/`install_target.rs`, plus `skills_sh.rs`/`skill.rs`/`discovery.rs`) outright, with no shim layer and no deprecation-notice window (commits `42896b7`, `45d203e`). This Rule's premises no longer hold: there is nothing left to *relocate*, and no *legacy commands* left to *shim*. Restated: `ktesio-engine::skills` is **built new** (git stays shell-out — ADOPTED; the deleted modules, recoverable in git history at/before `42896b7`, may inform the design — the manifest/lockfile split, commit-locking shape, shell-out approach — but are not reused as code, since they predate the hexagonal engine boundary, tokio, and the SQLite state store and would not compile inside it unchanged). A Skill Set remains `skills.json` + `skills.lock` **inside the Agent Home** — the per-instance file shape is a design choice independent of where the code that reads/writes it came from, and survives unchanged. The legacy-shim clause is **struck**: Epic 9 already resolved the deprecation/removal question via a clean release-boundary break (FR-37/38 amended in `epic...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
