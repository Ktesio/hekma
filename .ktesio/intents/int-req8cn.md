+++
id = "int-req8cn"
kind = "intent"
title = "Deferred: Reading calls is Operator-only"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-4-per-call-recor...~4#323a9d94"
+++

source_spec: spec-19-4-per-call-records-for-hosts.md (Ask First O1) summary: Reading calls is Operator-only; there is no tenant-scoped read credential. evidence: the calls routes sit in the Operator family (hekma-host auth table). Trigger: the owner's ruling on O1, or a multi-tenant Host asking for scoped reads.

Deferred from: From spec-19-4 (per-call records for Hosts) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
