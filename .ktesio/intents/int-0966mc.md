+++
id = "int-0966mc"
kind = "intent"
title = "Per-call records for Hosts: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-19-4-per-call-records-for-hosts.md@Tasks & Acceptance (2)/#b9296716"
+++

Part of: Per-call records for Hosts

Acceptance checks:
ac12: Given the proxy-owning engine opening a schema 1 segment, then it migrates it to 2 in one crash-atomic step, a crash between the DDL and the stamp re-runs cleanly, a read-only engine opening the same segment changes nothing, and an older binary opening a schema 2 segment skips it as newer (the row above).
ac13: Given the Registry mutex held by a test, then list_calls and call still complete; given a proxy writer batch committing while a read is mid-page, then neither blocks the other (WAL), and the perf-budgets --proxy gate (23.1: added latency ≤ 10 ms p99) still passes with the schema 2 indexes in place.
ac14: Given the facade, then Engine::list_calls/call and their Blocking twins return the same records and errors as the API on the same state directory, and a read-only Engine reads while a Service Host writes.
ac15: Given a recorded call, then it is listable within one batch window after the response is relayed (the records stream is unacked: documented, not guaranteed read-your-write), and a call still in flight is not listed.
ac16: Given the bench at --calls-seed 100000, then the unscoped, Run-scoped and problems first pages and the by-id probe each complete with p99 < 1 s (strict), reported as calls_listing.*_p99_ms with the seed and the segment count; the default report stays byte-equivalent; a local --calls-seed 1000000 number goes in the build report.
ac17: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own plus one independent pass briefed on the no-leak and authority threats) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-19-4-per-call-records-for-hosts.md (line 55)
