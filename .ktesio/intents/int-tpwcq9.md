+++
id = "int-tpwcq9"
kind = "intent"
title = "Deferred: The engine-tests OS-cfg allowlist covers the whole crates/ktesio-engine/tests/ directory while on..."
created = "2026-12-08"
links = ["touches:int-gdsy83"]
supersedes = ["int-63n98w"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The engine-tests OS-cfg allowlist covers ... a204baf5#23f4277d"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: The engine-tests OS-cfg allowlist covers the whole crates/ktesio-engine/tests/ directory while only memory.rs:605 uses cfg — narrow the allowlist to the single file. evidence: .github/workflows/ci.yml allowlist entry whitelists the directory; the corrected comment (vg-o2) names memory.rs:605 as the sole user. Narrowing is a CI behavior change, out of the comment-only scope of vg-o2. resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — the boundary gate's OS-cfg allowlist now ENUMERATES the engine test files (atomic_config_writes.rs, memory.rs) instead of whitelisting the whole tests/ directory; a new cfg use in any other test file must go data-driven (OsId::current) or join the enumerated list with a justification comment in the same change.

Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
