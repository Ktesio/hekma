+++
id = "int-cdmah0"
kind = "intent"
title = "Deferred: Not built yet: a test that a held call retried across the upgrade is held again on the successor"
created = "2026-12-01"
supersedes = ["int-c53kh1"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-2-handoff-mode-a...~4#63950d2f"
+++

source_spec: spec-24-2-handoff-mode-and-in-place-upgrades.md (T8, T9, T10, T11) summary: Not built yet: a test that a held call retried across the upgrade is held again on the successor; hekma self-update triggering the upgrade; direct-held agents released rather than stopped (O7); Windows (WSADuplicateSocket and the lock gap); the default flip. evidence: the spec's phase logs. Trigger: the next 24-2 phases, in that order. resolved-in-part by story 24-2 (2026-12-01): hekma self-update triggers the in-place upgrade (crates/hekma/src/cli/self_update.rs calls serve::upgrade); the held-call ret...

Deferred from: From spec-24-2 (Handoff Mode and in-place upgrades) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
