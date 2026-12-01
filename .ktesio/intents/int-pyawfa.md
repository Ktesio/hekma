+++
id = "int-pyawfa"
kind = "intent"
title = "Deferred: drain on a wire Run rejects and closes at once"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-4-wire-hold-rele...~5#84cb4a66"
+++

source_spec: spec-23-4-wire-hold-release-reroute-reject.md (Tasks: drain on a wire Run) summary: drain on a wire Run rejects and closes at once; it does not hold, wait out a bounded drain, then reject. evidence: crates/hekma-host/src/control/routes.rs (act_one). Trigger: a request for a bounded wire drain.

Deferred from: From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
