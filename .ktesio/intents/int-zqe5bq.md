+++
id = "int-zqe5bq"
kind = "intent"
title = "Deferred: Attach/detach vs start TOCTOU"
created = "2026-12-08"
supersedes = ["int-9jqhp5"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Attach/detach vs start TOCTOU 0f69ec4f#454e8a24"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: Attach/detach vs start TOCTOU — the backing row read/write and the supervisor's start-path snapshot are not mutually atomic (attach landing between a start's backing read and spawn; detach clearing the row after the read but before launch), and the terminal-state guard's check is separate from the row write. evidence: Real windows under AD-17's ADOPTED coarse two-mutex model (registry-lock-only attach was the ratified Task 4.4 design); consequences are bounded (a started agent with an injected dir whose row then vanishes, self-correcting at the next stop/start) and single-operator CLI usage makes them theoretical today. Belongs to AI-63(b)/AD-17's replacement locking-model decision due before Epic 7, not to this story. resolved: story 15-6 (spec-15-6-memory-atomicity, 2026-10-17) — the windows are closed at the shared SQLite store, not with locks (std mutexes are process-local; the CLI's one-Engine-per-command shape races across processes). Attach/detach run guard + conflict check + row write inside ONE BEGIN IMMEDIATE transaction; start's → starting transition persists state + reads the authoritative backing in the same CONDITIONAL transaction (a mid-window attach/detach rolls it back with a typed, retryable refusal naming both sides); the guard-vs-write gap inside attach is closed by the in-txn guard re-evaluation; busy_timeout (5000ms, the stop-ladder precedent) bounds concurrent writers with a typed busy error. Locked model untouched (AD-17/AD-18 stand). Windows pinned by crates/hekma-engine/tests/memory_atomicity.rs (two-Engine same-root harness) + store-level rollback pins in store/sqlite.rs.

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
