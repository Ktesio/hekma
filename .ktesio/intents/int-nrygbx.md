+++
id = "int-nrygbx"
kind = "intent"
title = "Deferred: The plan pin now reads the production statements and forbids any walk of runs outside the v16 lis..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-5-hekma-ps.md (a...~2#2713d50c"
+++

source_spec: spec-21-5-hekma-ps.md (adversarial review 1, L2 — the plan facts) summary: The plan pin now reads the production statements and forbids any walk of runs outside the v16 listing indexes. Two plans remain linear in their index: --all's open arm and the healthy count walk idx_runs_open (every open Run; the count also probes the table for status/anomalies), and the ended arm sorts the window's rows per page (USE TEMP B-TREE). After an ANALYZE on a mostly-open store the planner may prefer a bare scan for the count-all and healthy arms; Hekma never runs ANALYZE today. A covering pa...

Deferred from: Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
