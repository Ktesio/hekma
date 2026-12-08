+++
id = "int-hp7xpk"
kind = "intent"
title = "Deferred: A detached child that exits long after its handle dropped is reaped only once at drop"
created = "2026-12-08"
supersedes = ["int-s33xm9"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A detached child that exits long after it... baca6616#14b1e4ba"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: A detached child that exits long after its handle dropped is reaped only once at drop — a long-lived embedding host can accumulate zombie entries until the host exits (kt CLI processes exit immediately, so CLI usage is unaffected). evidence: epic-12 step-04 edge-case-hunter (round 1, 2026-09-15) — a lazy-reaper arm in the backend (poll detached children this process spawned) is a small design task for an embedding-focused story. resolved: 2026-09-22 hardening batch — the detached arm of UnixProcess::drop hands a still-alive child to spawn_detached_reaper (a blocking wait thread, AD-12 thread precedent; zero shared state), pinned by a_detached_handle_dropped_while_the_child_is_alive_reaps_the_later_exit (ECHILD observable).

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
