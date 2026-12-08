+++
id = "int-g6z2xd"
kind = "intent"
title = "Deferred: A compacted Run forgot whether it was priced"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A compacted Run forgot whether it was priced 4da5fc0f#e5795bda"
+++

source_spec: docs-port findings item 25 (Websites & Content re-run at 284afd81; ruling dec-pzyra8) summary: A compacted Run forgot whether it was priced. A Run with no cost and no Rate shows — while live, but its compacted summary kept only cost_micros (non-optional), so hekma run show printed $0.00 (estimated) and the JSON and the Control API's 410 compacted_run body said cost_micros: 0: a fabricated zero (AI-18). evidence: crates/hekma-engine/src/domain/runs/retention.rs (CompactedRun), crates/hekma-engine/src/store/retention_sqlite.rs (compact_one, compacted_run), crates/hekma/src/cli/run.rs (render_compacted_text, usage_cell). Trigger: ruled 2026-12-03. resolved: schema 31 adds compacted_runs.priced, set at compaction by the live view's rule (RunView::priced, shared with usage_cell); CompactedRun.cost_micros is Option<i64> (null when unpriced) with pricing_known; a pre-31 summary with a cost is priced, a zero one keeps $0.00 with a may-be-unpriced line (decision dec-1waxdz); tests compaction_records_whether_the_run_was_priced_by_the_live_rule, a_summary_compacted_before_v31_is_priced_by_its_cost_or_says_pricing_is_unknown, a_compacted_unpriced_run_keeps_no_cost_and_a_priced_one_keeps_its_cost, a_compacted_unpriced_run_shows_a_dash_and_an_older_zero_says_its_pricing_is_unknown the extended a_compacted_run_answers_410_with_its_summary_where_the_cli_shows_it; after review, an unreadable Policy resolution never stops a pass (an_unreadable_policy_resolution_never_stops_compaction_and_leaves_pricing_unknown, an_unreadable_policy_resolution_is_named_and_the_pass_carries_on) and a priced zero stays $0.00 end to end (a_compacted_priced_run_with_no_cost_keeps_a_true_zero) 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
