+++
id = "int-wbggrq"
kind = "intent"
title = "hekma ps and Run listing"
created = "2026-12-08"
supersedes = ["int-6jtrye", "int-c7q48q"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-5-hekma-ps.md#2f3fd6ca.4eeecad6"
+++

Problem: Runs are first-class entities now (21-2's registry, 21-9's labels, 21-3's resolved Policies), but the only listings are hekma agent list (the supervised-instance projection) and one-Run-at-a-time hekma run show. There is no CONTROL column anywhere, no Run Status or Anomaly view across the Fleet, no Selectors on listings, no paging (select_runs caps at 1000 and returns whole rows), no GET /v0/runs list route, and the SSE stream carries no frame ids, no filter and no resume. FR-50's exception-first operator view — the surface UJ-5 watches — does not exist, and the store has no re...

Acceptance checks:
ac1: Given Runs in every shape — an active healthy Run, an active Run with the breach Anomaly (a latched block), a held Run, an ended Run with the failed Anomaly ended 2 days ago, an ended clean Run ended 2 days ago, and an ended Run with an Anomaly ended 20 days ago — when hekma ps runs with no flags, then the first three exception Runs and the recent failed one are listed (newest run id first), the 20-day-old one is not (outside the 7-day window), the healthy Run is not listed but is counted, and the footer names the listed and healthy counts; --all additionally lists the recent clean ended Run, still not the 20-day-old one.
ac2: Given a supervised Run whose metering source is self-reported, then its CONTROL cell reads supervised (no wire); given a child Run, then its row shows the run id where the process-owning rows show the instance name.
ac3: Given a Run under a Policy that sets a per-run token ceiling (source policy:<name> in run_policy), when hekma ps --json runs, then the item's headroom is computed against THAT resolved ceiling with its source named, and after the Policy is lowered and re-resolved (21-3's change job), the next hekma ps shows the new headroom — never a stale or configured-only figure; an unpriced Cost Cap shows the unpriced-model Anomaly in the row, never a fabricated $0.00 headroom.
ac4: Given a latched block breach, then the row's ANOMALIES cell renders breach[block] (each latched action) and --json carries latched: [{dimension, scope, action}] — a fenced agent never reads as merely healthy (the 19-2 deferral's slice).
ac5: Given more Runs than one page, when hekma ps --limit 2 runs twice (the second with the printed cursor), then the two pages are disjoint, ordered run_id DESC, next_cursor is null exactly when the read is exhausted, and rows that change status between pages neither duplicate nor reorder (the keyset is run_id); --limit 0 means the maximum (1000) and --limit 1001 clamps to 1000 with a stderr note.
ac6: Given a cursor that is not the codec's form (or a v2: prefix from a future shape), then the CLI exits 2 and GET /v0/runs answers 400 invalid-cursor; given --selector team=core,env=prod, then only Runs carrying both labels (bound or caller) appear in whichever view is active, and a Selector matching more than 1000 Runs still pages (the verb cap does not apply to listings).
ac7: Given GET /v0/runs?view=all&selector=…&limit=…&cursor=… with the operator bearer, then it returns {schema_version, view, selector, items, next_cursor, counts} with items byte-shape-equal to the CLI's --json items, 401 without a credential, 400 invalid-selector/invalid-cursor/invalid-limit on bad params; every filter, Selector and page parameter of hekma ps has its equivalent (FR-50 parity).
ac8: Given an SSE client with no Last-Event-ID, then every event frame carries id: <outbox seq> (the lagged frame carries none); given a reconnect with Last-Event-ID: N, then the server replays outbox rows with seq > N through the active selector filter before streaming live, with no duplicate and no gap at the seam; given N below the outbox floor or past the tail, then the connect answers 409 with the typed code (never a clamp); given ?selector=team=core, then only events whose subject Run currently carries the label are delivered, and events naming no Run are dropped.
ac9: Given a v15 state dir (21-3 merged), when the engine opens, then user_version is 16 and the three partial indexes exist; the listing queries' EXPLAIN QUERY PLAN show index reads only (no SCAN on runs), pinned by tests at v16 shape.
ac10: Given hekma ps and hekma agent list on the same state dir, then both work unchanged beside each other: agent list's human table and --json document are byte-identical to before (the frozen projection), and ps reads only Run tables.
ac11: Given the bench at --ps-seed 10000, then the first exceptions page (default limit) plus counts completes with p99 < 1 s (strict), reported as ps_listing.ps_first_page_p99_ms alongside the seed and the counts cost; the default (no-flag) report stays byte-equivalent; a local --ps-seed 100000 run's number goes in the build report (NFR-4's 10k/100k/1M ladder stays 24.4's).
ac12: Given an empty state dir, then hekma ps prints the empty note and exits 0, creating nothing and starting no host.
ac13: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; one independent review pass done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-5-hekma-ps.md at 7c0a48bf3af5
