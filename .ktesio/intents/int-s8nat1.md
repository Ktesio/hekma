+++
id = "int-s8nat1"
kind = "intent"
title = "Deferred: In-memory park loss at engine death (observed pending buffer + self-reported parked tail die with..."
created = "2026-12-02"
supersedes = ["int-96vkmm"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@In-memory park loss at engine death (obse... 34afc7f6#3f1f82a0"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: In-memory park loss at engine death (observed pending buffer + self-reported parked tail die with the process) is acknowledged only in a code comment — the AI-18 comment-only-caveat shape; the crash window skips un-drained usage silently at adoption (cursor re-drifts to log end). evidence: epic-12 step-04 blind-hunter (round 1, 2026-09-15) — pre-existing crash-window family from Epic 3; an adoption-time diagnostic naming the possible un-flushed usage window would make it surfaced-not-silent. resolved: 2026-09-22 hardening batch — the successful-adoption path emits the park-loss note through the DiagnosticSink choke point (domain/supervisor/reaper.rs adopt_orphans), pinned by adopt_orphans_surfaces_the_park_loss_window_on_a_successful_adoption.

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
