+++
id = "int-3p3dzf"
kind = "intent"
title = "Deferred: The plan pin now reads the production statements and forbids any walk of runs outside the v16 lis..."
created = "2026-12-03"
supersedes = ["int-eeat0g"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The plan pin now reads the production sta... e60b805f#1a75a552"
+++

source_spec: spec-21-5-hekma-ps.md (adversarial review 1, L2 — the plan facts) summary: The plan pin now reads the production statements and forbids any walk of runs outside the v16 listing indexes. Two plans remain linear in their index: --all's open arm and the healthy count walk idx_runs_open (every open Run; the count also probes the table for status/anomalies), and the ended arm sorts the window's rows per page (USE TEMP B-TREE). After an ANALYZE on a mostly-open store the planner may prefer a bare scan for the count-all and healthy arms; Hekma never runs ANALYZE today. A covering partial index (run_id) WHERE status='active' AND anomalies='' would make the healthy count index-only. evidence: store/runs_sqlite.rs (listing_arms, listing_healthy_count), store/runs_sqlite/tests.rs (the_listing_queries_read_indexes_only_never_a_table_scan); 6/30 ms at 10k/100k. Trigger: story 24.4's 1M-Run ladder, or the first ANALYZE the engine runs. resolved-in-part by story 24-4 (2026-12-01): schema v25's idx_runs_healthy makes the healthy count index-only (pinned as COVERING INDEX) and the 1M ladder ran (90.9 ms first page); the --all open arm still walks idx_runs_open, the ended arm still sorts per page, and the engine still never runs ANALYZE. Trigger: a measured planner miss or the first ANALYZE.

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
