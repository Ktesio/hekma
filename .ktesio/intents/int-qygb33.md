+++
id = "int-qygb33"
kind = "intent"
title = "Deferred: hermes.rs module doc claims later tests start from a pristine PATH"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~2#e72cfedc"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: hermes.rs module doc claims later tests start from a pristine PATH — true only on the happy path while the restore is not panic-safe. evidence: crates/ktesio-engine/tests/hermes.rs:21-28 "restored at teardown so any test added to this binary later starts from a pristine environment" holds only if no test panics between install and restore; wording should soften or follow the RAII fix above. resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — with the PathGuard Drop restore the claim is now...

Deferred from: Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
