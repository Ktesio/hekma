+++
id = "int-hh4ajc"
kind = "intent"
title = "Event-bus resync helper + ratified subscriber-active budget"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-10-3-event-bus-resync-and-subscriber-budget.md#e73c7237"
+++

Problem: Two ratified deferrals from story 7-2/7-5 remain open. (a) The event bus delivers at-most-once in the crash window between durable append and publish — the documented recourse is "query APIs," but the host must hand-roll the backfill from three different log formats. (b) The perf budgets are measured with zero subscribers; a host using the epic's own subscription surface has no budget statement covering fan-out cost (measured-and-reported only, ~unquantified).

Acceptance checks:
ac1: Given committed events a subscriber missed (crash window), when the host calls the resync helper, then it receives exactly those events as EngineEvents, in commit order.
ac2: Given the perf harness, when run in CI mode, then the subscriber-active overhead is gated (not merely reported) at the documented budget.
ac3: Given the workspace battery, then everything passes.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-10-3-event-bus-resync-and-subscriber-budget.md
