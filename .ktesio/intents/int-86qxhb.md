+++
id = "int-86qxhb"
kind = "intent"
title = "Deferred: No test pins that a manifest declaring kind hermes WITHOUT a [lifecycle.start] table yields NoSta..."
created = "2026-12-03"
links = ["touches:int-gdsy83"]
supersedes = ["int-nqjmk6"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@No test pins that a manifest declaring ki... beabdd7a#a3a7a178"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: No test pins that a manifest declaring kind hermes WITHOUT a [lifecycle.start] table yields NoStartTemplate with no builtin-table fallback. evidence: The new precedence test (blind-19) covers only manifest-with-start beating the builtin table; the no-start-table complement relies on pre-existing engine semantics in resolve_start_launch (crates/ktesio-engine/src/adapter/mod.rs:275). resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — resolve_start_launch_of_a_hermes_manifest_without_start_yields_no_start_template (adapter/mod.rs, its comment names this deferral) pins the complement: kind hermes without [lifecycle.start] yields NoStartTemplate; the builtin gateway launch is never a fallback for a manifest re-read.

Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
