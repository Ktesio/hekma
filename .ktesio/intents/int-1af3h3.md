+++
id = "int-1af3h3"
kind = "intent"
title = "Deferred: SQLite migration steps are not crash-atomic"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: 5-1-attach-a-managed-fil...~2#3323e5b5"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: SQLite migration steps are not crash-atomic — each SCHEMA_Vn batch runs before its PRAGMA user_version stamp, so a crash between them re-runs the batch on reopen and dies on "table already exists". evidence: Pre-existing pattern for V1→V4 (this story only followed it for V5); never observed in the wild because the batch+stamp window is milliseconds and desktop state DBs are small. Proper fix = wrap each step in BEGIN IMMEDIATE…COMMIT across ALL versions, one focused migration-hardening change. resolved: story 11-3 (B...

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
