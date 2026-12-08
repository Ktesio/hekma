+++
id = "int-g30s10"
kind = "intent"
title = "Deferred: hermes.rs module doc claims later tests start from a pristine PATH"
created = "2026-12-08"
links = ["touches:int-gdsy83"]
supersedes = ["int-3wr2ae"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hermes.rs module doc claims later tests s... 12d78866#89735796"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: hermes.rs module doc claims later tests start from a pristine PATH — true only on the happy path while the restore is not panic-safe. evidence: crates/ktesio-engine/tests/hermes.rs:21-28 "restored at teardown so any test added to this binary later starts from a pristine environment" holds only if no test panics between install and restore; wording should soften or follow the RAII fix above. resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — with the PathGuard Drop restore the claim is now unconditional; the doc names the guard and its panic-safety explicitly.

Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
