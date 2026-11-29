+++
id = "int-2zff05"
kind = "intent"
title = "Story 8.1: Build the skills-provisioning foundation in `ktesio-engine::skills`"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: *(Rewritten 2026-07-14 — ratified re-scope, Story 9-3 Part B. Originally "Relocate the install/lock machinery into the engine"; Epic 9 deleted the modules this story planned to relocate, so the premise changed from relocating existing code to building it fresh. Kept as its own story per Islam's ratification, not merged into 8-2.)* As the Ktesio maintainer, I want a fresh `ktesio-engine::skills` module — Skill Set types, a git shell-out helper, and per-Agent-Home `skills.json`/`skills.lock` read/write — built new inside the engine's hexagonal boundary, So that Stories 8-2/8-3 have a tested foundation to provision and manage Skills on, without depending on code that no longer exists. (AD-16, corrected; enables FR-35..36)

Part of Epic 8: Provision Skills and Migrate Legacy Users.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the `ktesio-engine` crate and no surviving skill-manager code anywhere in the workspace (removed by Epic 9) **When** the `skills` module is built **Then** `ktesio-engine::skills` defines the Skill Set types (a skill entry; its source — git ref or local path; its locked commit), a git shell-out helper (ADOPTED: shell out, no libgit2 — consistent with the deleted implementation's approach), and read/write for a per-Agent-Home `skills.json` (declared skills) + `skills.lock` (resolved commits) pair, reachable only through the engine's public API (AD-2) **And** the design is informed by, but not copied from, the deleted `crates/kt/src/{manifest,lockfile,git,install_target}.rs` (recoverable in git history at/before commit `42896b7`) — reused for the *shape* of the problem (manifest/lockfile split, commit-locking, shell-out git), not as code, since the old implementation predates the hexagonal boundary and cannot compile inside it unchanged **And** the module carries its own new unit-test suite proving parse/validate/lock-write/lock-read round-trips (the deleted CLI-level tests — `adoption_cli`, `install_default`, `install_fallback`, `publish` — exercised a command surface that no longer exists and cannot be resurrected as-is; treat them as a source of test-case ideas, not test code, when writing the new suite) **And** coverage stays ≥95% on the new module (NFR-3 — no relocation discount applies, because nothing is being relocated) (line 811)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 801)
