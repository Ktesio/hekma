+++
id = "int-py9g7q"
kind = "intent"
title = "Deferred: Engine::list_runs still assembles its page under the registry mutex (the registry owns the one re..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-5-hekma-ps.md (a...#d7dc6796"
+++

source_spec: spec-21-5-hekma-ps.md (adversarial review 1, M6 — the listing half) summary: Engine::list_runs still assembles its page under the registry mutex (the registry owns the one read-only connection), so a large listing briefly contends with the supervisor's poll. The SSE filter half is fixed (the snapshot fast path answers open Runs lock-free), and the API default page is now 50, not 1000, so an unparameterised read is ~300 point reads, not ~6,000. Measured: the first page plus counts is 6.08 ms p99 at 10k Runs and 30.06 ms at 100k (docs/testing.md), the same lock posture as run s...

Deferred from: Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
