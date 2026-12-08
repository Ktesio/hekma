+++
id = "int-4s13rp"
kind = "intent"
title = "Deferred: Semantic split between store and registry"
created = "2026-12-08"
supersedes = ["int-havw4a"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Semantic split between store and registry 11a0da00#43640063"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: Semantic split between store and registry — StateStore::upsert_memory_backing documents REPLACE-on-re-attach (kind + timestamp overwritten) while Registry::attach_memory promises idempotent re-attach keeps the original timestamp and never changes kind; any future caller bypassing the registry guard can violate the A-6 invariant through sanctioned store behavior. evidence: Both behaviors are individually documented and tested; the invariant currently holds only because every caller goes through the registry. Hardening option: make the store reject kind-changes on an existing row (UNIQUE conflict → typed error) so the invariant lives below the registry too. resolved: 2026-09-22 hardening batch (PR #232 / a5a763a) — port-level A-6 now lives below the registry: StateStore::upsert_memory_backing REJECTS a kind-change on an existing row (StoreError::MemoryBackingKindConflict naming attached + requested, row byte-unchanged), pinned by upsert_memory_backing_rejects_a_kind_change_and_keeps_the_row (store/sqlite.rs); a same-kind upsert keeps the documented REPLACE shape (the registry passes the ORIGINAL timestamp, so idempotence holds end to end), and story 15-6's attach_memory_backing_txn re-runs the same conflict check under the BEGIN IMMEDIATE write lock.

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
