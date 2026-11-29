+++
id = "int-72vts3"
kind = "intent"
title = "Deferred: Semantic split between store and registry"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: 5-1-attach-a-managed-fil...~3#2e70fc34"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: Semantic split between store and registry — StateStore::upsert_memory_backing documents REPLACE-on-re-attach (kind + timestamp overwritten) while Registry::attach_memory promises idempotent re-attach keeps the original timestamp and never changes kind; any future caller bypassing the registry guard can violate the A-6 invariant through sanctioned store behavior. evidence: Both behaviors are individually documented and tested; the invariant currently holds only because every caller goes through the registry. Hardening opt...

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
