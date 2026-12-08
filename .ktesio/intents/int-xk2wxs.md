+++
id = "int-xk2wxs"
kind = "intent"
title = "Deferred: A child Run's stop/pause/resume/drain are refused per Run (verb-unavailable, naming the depth) be..."
created = "2026-12-08"
supersedes = ["int-5yb8db"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A child Run's stop/pause/resume/drain are... 6845d879#7ec07f60"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: Run → instance verb mapping) summary: A child Run's stop/pause/resume/drain are refused per Run (verb-unavailable, naming the depth) because the wire-verb cells at announced are unavailable; hold/release/reroute/reject do not take a Selector yet. The fan-out module is verb-agnostic for them. evidence: domain/runs/verbs.rs (run_verb_target), crates/hekma/src/cli/fanout.rs. Trigger: story 23.4 (wire hold/reject) — flip the cells and adopt the fan-out for the hold family. resolved: story 23-4 (hekma hold|release|reroute|reject take --selector through the fan-out: crates/hekma/src/cli/hold.rs fanout::run_selector; run_verb_target still refuses a child's stop/pause/resume/drain by design) 2026-12-01

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
