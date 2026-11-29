+++
id = "int-g009hh"
kind = "intent"
title = "Deferred: The engine-tests OS-cfg allowlist covers the whole crates/ktesio-engine/tests/ directory while on..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~3#4fabcbe4"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: The engine-tests OS-cfg allowlist covers the whole crates/ktesio-engine/tests/ directory while only memory.rs:605 uses cfg — narrow the allowlist to the single file. evidence: .github/workflows/ci.yml allowlist entry whitelists the directory; the corrected comment (vg-o2) names memory.rs:605 as the sole user. Narrowing is a CI behavior change, out of the comment-only scope of vg-o2. resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — the boundary gate's OS-cfg allowlist now ENUMERATES the ...

Deferred from: Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
