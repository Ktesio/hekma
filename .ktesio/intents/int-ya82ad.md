+++
id = "int-ya82ad"
kind = "intent"
title = "Deferred: SQLite migration steps are not crash-atomic"
created = "2026-12-08"
supersedes = ["int-d3bxjv"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@SQLite migration steps are not crash-atomic 806d6872#2882f209"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: SQLite migration steps are not crash-atomic — each SCHEMA_Vn batch runs before its PRAGMA user_version stamp, so a crash between them re-runs the batch on reopen and dies on "table already exists". evidence: Pre-existing pattern for V1→V4 (this story only followed it for V5); never observed in the wild because the batch+stamp window is milliseconds and desktop state DBs are small. Proper fix = wrap each step in BEGIN IMMEDIATE…COMMIT across ALL versions, one focused migration-hardening change. resolved: story 11-3 (B3, PR #181 / bee7d48) 2026-09-11 — migrate_step runs each version's DDL and its user_version stamp inside ONE BEGIN IMMEDIATE transaction, with the legacy-freeze fail-loud contract pinned (migration_legacy_freeze_in_the_alter_window_fails_loud) (marker appended by the 2026-09-22 hardening batch; the fix shipped before the convention caught up).

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
