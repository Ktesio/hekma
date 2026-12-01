+++
id = "int-fskb38"
kind = "intent"
title = "Deferred: GET /v0/runs/{id} answers 404 for a compacted Run"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-4-scale-substrat...~4#43db63f1"
+++

source_spec: spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (the compacted read over the API) summary: GET /v0/runs/{id} answers 404 for a compacted Run; only hekma run show and Engine::compacted_run read the summary. evidence: crates/hekma-host/src/control/routes.rs. Trigger: a Host asking for compacted Runs over the API.

Deferred from: From spec-24-4 (scale substrate) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
