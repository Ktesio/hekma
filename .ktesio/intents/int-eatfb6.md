+++
id = "int-eatfb6"
kind = "intent"
title = "Deferred: 21-5 (hekma ps, list_runs, RunSummary) was not merged into the 21-6 base, so hekma budget show --..."
created = "2026-12-08"
supersedes = ["int-mgffnd"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@21-5 (hekma ps, list_runs, RunSummary) wa... 2c45df13#e46b179b"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: budget show; the select route) summary: 21-5 (hekma ps, list_runs, RunSummary) was not merged into the 21-6 base, so hekma budget show --selector pages over the capped Selector read (at most 1000 Runs, sorted by run id, --limit/--cursor applied client-side) instead of 21-5's indexed listing pages; POST /v0/runs/select answers each Run as its RunRecord (run id, depth, wire path, status, Anomalies, parent, instance) rather than RunSummary; a bare hekma budget show (every open Run) is refused — name a target or a Selector; and the set act's lost-patience note points at hekma run show <run-id> rather than hekma ps. evidence: crates/hekma/src/cli/budget.rs (show), crates/hekma-host/src/control/dto.rs (SelectDocument.runs), crates/hekma/src/cli/host_client.rs (transport_error). Trigger: story 21-5 merging — move budget show --selector onto list_runs paging, answer select with RunSummary, list every open Run with no target, and name hekma ps in the note. resolved: the 21-5 merge into ktesio/21-6-selectors-budget (2026-11-12) — POST /v0/runs/select answers each Run as its RunSummary listing row (Engine::select_run_summaries: the capped act set assembled in one snapshot); hekma budget show --selector and a bare hekma budget show page the Run listing (list_runs, the --all view, its opaque cursor) instead of a client-side cap; the set act's lost-patience note points at hekma ps --all. Pinned by budget_cli (bare show, a malformed cursor), the budget_cli Unix paging leg, and control_api's select rows.

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
