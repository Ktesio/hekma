+++
id = "int-3anqje"
kind = "intent"
title = "Per-call records for Hosts"
created = "2026-11-30"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-19-4-per-call-records-for-hosts.md#9e4042d3"
+++

Problem: The shared Metering Proxy (23.1) writes one content-free record per proxied call into the calls store, and nothing reads it. A Host that runs agent workloads through Hekma cannot see which calls a Run made, which key made them, how each was answered (passed, refused by the block fence, an upstream error, a client that hung up), how long they took or what they used; it can only see the Run's rolled-up usage. It cannot answer "why did that call fail" or "which calls did this Run Key make", and the embedder has no facade method for any of it. The records also have no stated contract f...

Acceptance checks:
ac1: Given calls of every shape recorded by the shared proxy — a completed 200, a completed 429 from the upstream, a call refused by the block fence, an upstream transport failure, a client that disconnected, and a call closed crash or reco... (line 44)
ac2: Given a Run and its child Run, each with calls, then run=<child> returns only the child's calls and run=<parent> only the parent's (a listing never expands a subtree); given token_id, outcome, disposition, status_class, model, depth and ... (line 45)
ac3: Given limit=2 read twice (the second with the printed cursor) over a window of five records, then the pages are disjoint, descending, next_cursor is null exactly when the read is exhausted, a record that closes between the pages with an ... (line 46)
ac4: Given a cursor that is not the codec's form, a v2: prefix, or a Run cursor (its id is a run id), then GET /v0/calls answers 400 invalid-cursor and hekma calls list exits 2; given a calls cursor on GET /v0/runs?cursor=… or hekma ps --cu... (line 47)
ac5: Given from and to (RFC 3339), then the window is half-open on the call's start (from inclusive, to exclusive) and bounds the id range, so a record starting exactly at from is listed and one starting exactly at to is not; an unparseable t... (line 48)
ac6: Given GET /v0/calls/{call_id} for a record in an older segment, then the record is returned; an unknown id is 404 call-not-found; a malformed id is 400 invalid-call-id; hekma calls show prints the same record (--json equal to the API's i... (line 49)
ac7: Given a Run Key (including the key of the very Run whose calls are asked for), a refresh credential, an announce credential and a proxy-access credential (test seams for the last two), then GET /v0/calls and GET /v0/calls/{call_id} answe... (line 50)
ac8: Given the no-leak matrix, then with a sentinel provider key, a sentinel Run Key, a sentinel prompt and a sentinel response body sent through the proxy, every new surface (listing and by-id JSON, the human table, --json, every error body,... (line 51)
ac9: Given no calls/ directory (the proxy never recorded a call, or an embedder with the proxy disabled), then the listing is 200 with no items, no cursor and no error, and hekma calls list prints the empty note and exits 0 creating nothing; ... (line 52)
ac10: Given a seeded segment of more rows than the scan budget and a filter that matches almost nothing (the test lowers the budget), then the first page returns the matches found so far with scan_limited: true, a non-null next_cursor and sear... (line 53)
ac11: Given EXPLAIN QUERY PLAN for each production statement at schema 2 (the unscoped page, the Run-scoped page, the problems page, the by-id probe, the windowed page), then each reads an index (SEARCH or SCAN … USING INDEX) with no USE TEM... (line 54)
ac12: Given the proxy-owning engine opening a schema 1 segment, then it migrates it to 2 in one crash-atomic step, a crash between the DDL and the stamp re-runs cleanly, a read-only engine opening the same segment changes nothing, and an older... (line 55)
ac13: Given the Registry mutex held by a test, then list_calls and call still complete; given a proxy writer batch committing while a read is mid-page, then neither blocks the other (WAL), and the perf-budgets --proxy gate (23.1: added latency... (line 56)
ac14: Given the facade, then Engine::list_calls/call and their Blocking twins return the same records and errors as the API on the same state directory, and a read-only Engine reads while a Service Host writes.
ac15: Given a recorded call, then it is listable within one batch window after the response is relayed (the records stream is unacked: documented, not guaranteed read-your-write), and a call still in flight is not listed.
ac16: Given the bench at --calls-seed 100000, then the unscoped, Run-scoped and problems first pages and the by-id probe each complete with p99 < 1 s (strict), reported as calls_listing.*_p99_ms with the seed and the segment count; the default... (line 59)
ac17: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own plus one independent pass briefed on the no-leak and authority t... (line 60)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-19-4-per-call-records-for-hosts.md
