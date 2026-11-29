+++
id = "int-1hz0ep"
kind = "intent"
title = "Deferred: A Host-provided diagnostic sink"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~13#0b8c4a5b"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md summary: A Host-provided diagnostic sink — the closure for the TWO allowlisted AD-12 stderr diagnostics (domain/supervisor.rs's memory-delivery notice and enforcement breadcrumb). Routing them through a sink the Host injects (instead of best-effort eprintln!) is a PUBLIC-API design change, beyond the story's additive scope — deferred to a future story. evidence: The embed-clean audit (crates/ktesio-engine/tests/embed_clean.rs) allowlists exactly these two sites, each pinned by a ...

Deferred from: Deferred from: implementation of spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
