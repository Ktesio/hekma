+++
id = "int-pgn5n6"
kind = "intent"
title = """Deferred: The review's "leave out observed Runs" rule was wrong"""
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The parked set excluded endpoint-announce... f7daa962#c0af1e91"
+++

The parked set excluded endpoint-announced Runs whose first call is parked (verification pass on PR #513). source_spec: docs-port findings item 25, verification of 9e9d13dd summary: The review's "leave out observed Runs" rule was wrong. An endpoint announce creates an observed Run with no wire path, a Lease and a Run Key, which becomes announced only when its first call closes. A first call parked by a hold or a pause above it let the Lease lapse, and the sweep silenced and ended the Run, revoking the key the waiting call carried. hold_beneath also skipped such Runs while announce.rs started them held. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (PARKED_RUNS_SQL), crates/hekma-engine/src/domain/runs/dispositions.rs (hold_beneath). resolved: one rule, REACHES_PROXY_SQL (a wire path, a Lease, or an active Run Key), ends the parked read and backs RunRecords::reaches_proxy, which hold_beneath uses; a test keeps the two texts equal; tests an_endpoint_announced_child_whose_first_call_is_parked_is_not_swept, the_parked_runs_read_ends_with_the_reaches_proxy_test_verbatim, and the observed and unreachable children in an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them; a failed Lease-term write at open now reaches the diagnostic sink; binding delete's ordering is documented and pinned by deleting_a_binding_ends_its_runs_and_frees_only_the_children_it_leaves_open 2026-12-04

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
