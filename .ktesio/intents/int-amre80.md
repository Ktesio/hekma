+++
id = "int-amre80"
kind = "intent"
title = "Deferred: Low follow-ups from the second review pass"
created = "2026-12-02"
supersedes = ["int-w0apf1"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Low follow-ups from the second review pass a3196d0f#a3c5f891"
+++

source_spec: spec-21-5-hekma-ps.md (independent review round 2 — READY with follow-ups) summary: Low follow-ups from the second review pass. (1) A long, lazily drained SSE replay can overflow the 1,024-slot event ring; the handover then emits a lagged frame whose skipped count covers events the client already received (nothing lost or duplicated, the frame is wrong) — heal a resume-mode lag by re-reading the outbox. (2) While a Selector filters out a long run of replayed events, the replay loop never checks for shutdown. (3) With a Selector the view arms no longer use their partial index and each page builds the full match set twice (measured ~20–40 ms per page and 70 ms per count at 200k matching Runs) — fold into the 24.4 listing-scale entry. (4) latest_process_run may attribute a pre-owner transition (such as starting) to the previous, ended owner Run and its labels (unverified on the start path). (5) The CI --ps-seed step re-runs every default perf gate (more minutes, more flake exposure); folding the flag into the serve step would avoid it. Also: writable_api_state leaks one engine and temp dir per test; the lazy-replay test pins order and dedup but not laziness. evidence: crates/hekma-host/src/control/sse.rs (the handover and replay loop), crates/hekma-engine/src/store/runs_sqlite.rs (the view arms with a Selector), RunRecords::latest_process_run, .github/workflows/ci.yml (the perf job). Trigger: story 24.4 (listing scale), a Host report of a false lagged frame, or the next CI-minutes review.

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
