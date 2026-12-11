+++
id = "int-a5det7"
kind = "intent"
title = "Deferred: runs_going_silent merges the lapsed-Lease read and the no-Lease idle read, and the sweep marked b..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The sweep recorded lease-expired for a Ru... f1fbb3d7#62e9147e"
+++

The sweep recorded lease-expired for a Run that never held a Lease. source_spec: docs-port findings item 29 (point 6, ruling dec-jamv76) summary: runs_going_silent merges the lapsed-Lease read and the no-Lease idle read, and the sweep marked both with the cause lease-expired, so a plain proxy client that went quiet was reported as having lost a Lease. evidence: crates/hekma-engine/src/domain/runs/lease.rs (sweep), crates/hekma-engine/src/store/runs_sqlite.rs (SWEEP_LEASE_SQL, SWEEP_INACTIVE_SQL); a_silent_mark_says_idle_without_a_lease_and_lease_expired_with_one failed before the fix (left: ["lease-expired"], right: ["idle"]). resolved: a Run with no Lease is marked with cause idle; a lapsed Lease stays lease-expired; runs.md, announce.md and control-api.md name both. 2026-12-10

Deferred from: From the docs-port findings, item 29 (silent cause; intent int-18ddq3, 2026-12-10)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
