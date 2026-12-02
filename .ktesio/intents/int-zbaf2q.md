+++
id = "int-zbaf2q"
kind = "intent"
title = "Deferred: PATH save/restore in the hermes e2e test is not panic-safe"
created = "2026-12-02"
supersedes = ["int-q6bnt6"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@PATH save/restore in the hermes e2e test ... 74cfaf7e#090ddb1c"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: PATH save/restore in the hermes e2e test is not panic-safe — an assert between the shim install and teardown skips the restore. evidence: crates/ktesio-engine/tests/hermes.rs installs the PATH shim mid-test and restores it only as trailing teardown code; a RAII/Drop guard (like the existing _shim guard) would make the restore unconditional. The shim-install site predates this diff (blind-3 asked only for save/restore). resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — the restore now runs through the PathGuard's Drop, so it fires even when an assert between shim install and test end panics (the suite's module doc states the panic-safe guarantee).

Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
