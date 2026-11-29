+++
id = "int-1ymd6f"
kind = "intent"
title = "Story 9.3: Reconcile the stale architecture and skill-manager docs (architect-owned)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As a reader of Ktesio's docs, I want the architecture document and the residual skill-manager docs to describe only the shipped product, So that no doc contradicts the retired CLI, and the AD-16 / Epic-8 skills plan reflects reality.

Part of Epic 9: Retire the Legacy Skill-Manager CLI.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** `docs/architecture.md` L136-222 **When** the reconciliation lands **Then** the stale Modules block, the Install/Search/Publish/Upgrade Command Flow, the skill-oriented Design Choices, and the See-Also links to `manifest.md`/`lockfile.md` are re-authored to the agent-runner architecture or removed — no `skills_sh.rs`/`lockfile.rs`/`manifest.rs` or `skills.json`/`skills.lock` reference remains as current architecture **And** `docs/lockfile.md` is removed or repurposed and `docs/manifest.md` is verified (skills.json → removed, or already `adapter.toml` → kept) with the architecture See-Also links corrected **And** AD-16 and Epic 8 are updated to reflect the retirement: Story 8-4 marked superseded, Story 8-1's "relocate existing kt modules" premise replaced by "build agent skill-provisioning in `engine::skills`," and Stories 8-2/8-3/8-5 re-anchored (proposals recorded for Islam's ratification, not applied unilaterally to the PRD) **And** `commands.md`, `get-started.md`, `installation.md`, `troubleshooting.md`, `README.md` are confirmed free of retired-command references (line 927)
ac2: **Given** a retired command name (e.g. `kt install`) **When** it is invoked on the pivot release **Then** `kt` exits non-zero with exactly one stderr line naming the retirement, the replacement, the migration doc, and the removal version (hidden behavior-free clap stubs or a top-level unknown-subcommand interceptor — no skill machinery retained) **And** the notice is covered by a test and appears on stderr only (line 946)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 919)
