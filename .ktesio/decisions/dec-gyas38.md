+++
id = "dec-gyas38"
kind = "decision"
title = "Change proposal: Retire the Legacy Skill-Manager CLI"
created = "2026-11-29"
tags = ["bmad", "change-proposal", "status-proposed"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-07-13.md#9d8ebcbd"
+++

Status: proposed

## Section 1 — Issue Summary
**Problem.** Ktesio completed its product pivot from a spec-kit-style **skill manager** to an **AI agent runner** at the planning and feature level — Epics 1–3 are merged to `main` (metering / budgets / cost-control live), and the README + `docs/` were repositioned to describe *only* the agent runner (`kt agent …`). But the **shipped `kt` binary never completed the pivot.** The command surface still is, and still presents itself as, the old skill manager.

**Evidence (verified against source, not memory):**

- `crates/kt/src/main.rs:173` — the top-level clap `about` is still `"Agentic skills package manager"`. `crates/kt/Cargo.toml:8` repeats it as the crates.io `description`, and `keywords = ["agentic", "skills", "package-manager", "cli"]` (both ship on the next publish).
- The `Commands` enum (`main.rs:181-307`) still wires **nine legacy skill-manager subcommands**: `init`, `install`, `search`, `publish` (+ `publish add`), `upgrade`, `list`, `show`, `doctor`, `uninstall` (alias `remove`). Their `*_AFTER_HELP` blocks still document `skills.json` / `.agents/skills` / `kt install docs:owner/repo/…` / `skills.sh`.
- Two of them collide by name with the new surface: top-level **`kt list` / `kt show`** are *skill* commands, distinct from `kt agent list` / `kt agent show`.
- Nine legacy handler modules back them (`cli/{init,install,search,publish,upgrade,list,show,doctor,uninstall}.rs`) over seven support modules exclusively theirs: `skills_sh.rs`, `discovery.rs`, `install_target.rs`, `manifest.rs`, `lockfile.rs`, `git.rs`, `skill.rs`.
- Legacy tests still exercise them: `crates/kt/tests/{adoption_cli,install_default,install_fallback,publish}.rs`, the skill-only half of `tests/helpers/mod.rs`, and two unit tests i...

Full text: _bmad-output/planning-artifacts/sprint-change-proposal-2026-07-13.md
