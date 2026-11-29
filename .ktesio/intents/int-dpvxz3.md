+++
id = "int-dpvxz3"
kind = "intent"
title = "Deferred: No test pins that a manifest declaring kind hermes WITHOUT a [lifecycle.start] table yields NoSta..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~4#712d5c05"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: No test pins that a manifest declaring kind hermes WITHOUT a [lifecycle.start] table yields NoStartTemplate with no builtin-table fallback. evidence: The new precedence test (blind-19) covers only manifest-with-start beating the builtin table; the no-start-table complement relies on pre-existing engine semantics in resolve_start_launch (crates/ktesio-engine/src/adapter/mod.rs:275). resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — resolve_start_launch_of_a_hermes_manifest_without_start_yie...

Deferred from: Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
