+++
id = "int-zk0mce"
kind = "intent"
title = "Deferred: The lift wrote only last_activity_at, so the Lease pass marked a Run silent at once when its Leas..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A Lease that lapsed while its Run was par... 69893195#c39c75db"
+++

A Lease that lapsed while its Run was parked silenced the Run at the first tick after the lift (review of PR #513). source_spec: docs-port findings item 25, review of PR #513 summary: The lift wrote only last_activity_at, so the Lease pass marked a Run silent at once when its Lease had lapsed while its calls waited. evidence: crates/hekma-engine/src/domain/runs/lease.rs (the lift). resolved: the lift renews a Lease that lapsed before it for one Lease term from the lift (the engine's lease_secs, carried on the writer's store, LeaseTerm); a live Lease is left as it is; test a_lease_that_lapsed_while_parked_is_renewed_for_one_term_at_the_lift 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
