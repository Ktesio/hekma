+++
id = "int-xphrdw"
kind = "intent"
title = "Deferred: Engine-observed usage channel remains lossy under store failure (drain_observed_for is deliberate..."
created = "2026-12-08"
supersedes = ["int-tnfb3r"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Engine-observed usage channel remains los... 5e9d3ecd#f6b4cdec"
+++

source_spec: spec-11-1-engine-robustness-batch.md summary: Engine-observed usage channel remains lossy under store failure (drain_observed_for is deliberately best-effort; no cursor, no retry) — governance/billing durability incomplete for un-cooperative agents. evidence: Blind-hunter finding from the 11-1 review (2026-09-11); durability design for the observed channel needs a product/ops call → 11-6. resolved: epic-12 story 12-4 (2026-09-15) — Islam ratified the AI-20/AI-47 proposal set ("recommended across the board"); the observed drain now mirrors the self-reported AI-41 treatment in crates/ktesio-engine/src/domain/supervisor.rs: a commit failure parks the minted events (Supervised::observed_park, retried as-is — never re-minted), the retry is bounded at 3 same-front failures with a loud SKIPPED diagnostic, the pending buffer itself is CAPPED at OBSERVED_PARK_MAX_EVENTS (1024 — review loop 1: the mechanism without which the park was unshippable; an unbounded buffer would have traded a store outage for engine-memory exhaustion), overflowing drops the OLDEST events with a loud diagnostic, and the terminal drain announces the loss explicitly (mode-aware diagnostics, review round 2's wording fix) — never silent best-effort loss. Pinned by the supervisor's an_observed_drain_* / an_observed_poisoned_event_* / an_oversized_observed_park_* / a_terminal_observed_drain_failure_* tests; the shared ingest-failure diagnostic is caller-factual for both channels (and MODE-aware per review loop 1: a MidRun drain states the park-and-retry truth, a terminal drain announces the loss without a retry claim).

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
