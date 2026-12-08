+++
id = "int-49b1j5"
kind = "intent"
title = "Deferred: A Host-provided diagnostic sink"
created = "2026-12-08"
links = ["touches:int-9c2ge6"]
supersedes = ["int-wt1js1"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A Host-provided diagnostic sink a8cc9555#7a56e4e6"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md summary: A Host-provided diagnostic sink — the closure for the TWO allowlisted AD-12 stderr diagnostics (domain/supervisor.rs's memory-delivery notice and enforcement breadcrumb). Routing them through a sink the Host injects (instead of best-effort eprintln!) is a PUBLIC-API design change, beyond the story's additive scope — deferred to a future story. evidence: The embed-clean audit (crates/ktesio-engine/tests/embed_clean.rs) allowlists exactly these two sites, each pinned by a fragment unique to its emission with a count==1 assertion; the allowlist exists precisely because the closure is an API change, not a deletion. Until closed, any new engine diagnostic repeats this review. resolved: story 10-2 (PR #180 / b590dc8) 2026-09-10 — DiagnosticSink shipped (opt-in, default stderr byte-identical), both AD-12 diagnostics routed through one choke point, the audit allowlist emptied with count==1 pins (marker appended by the 2026-09-22 retro sweep — the fix shipped before the convention caught up).

Deferred from: implementation of spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
