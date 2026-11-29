+++
id = "int-1y966k"
kind = "intent"
title = "Deferred: 21-5 (hekma ps, list_runs, RunSummary) was not merged into the 21-6 base, so hekma budget show --..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-6-selectors-and-...#15938606"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: budget show; the select route) summary: 21-5 (hekma ps, list_runs, RunSummary) was not merged into the 21-6 base, so hekma budget show --selector pages over the capped Selector read (at most 1000 Runs, sorted by run id, --limit/--cursor applied client-side) instead of 21-5's indexed listing pages; POST /v0/runs/select answers each Run as its RunRecord (run id, depth, wire path, status, Anomalies, parent, instance) rather than RunSummary; a bare hekma budget show (every open Run) is refused — name a target or a Selector; a...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
