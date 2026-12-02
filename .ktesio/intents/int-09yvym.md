+++
id = "int-09yvym"
kind = "intent"
title = "3.1: Meter self-reported usage into one durable ledger"
created = "2026-12-02"
supersedes = ["int-9wgmkz"]
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md#6ca2e998"
+++

As an Operator, I want the engine to ingest the agent's own usage accounting into a per-instance Usage Ledger, so that consumption is tracked from day one. (FR-19 self-reported half)

Acceptance checks:
ac1: AC-A (verbatim — usage batches land append-only, one txn per event, no double-count). Given the mock adapter declaring self-reported and emitting usage batches when usage arrives (including a replayed batch) then UsageEvents land in the append-only usage_events table with the minimum shape {instance id, run id, input tokens, output tokens, metering source, timestamp} (AD-7), one transaction per event, without double-counting. The usage_events DDL is ALREADY frozen to this shape (Epic 1 — id, instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at), so 3-1 needs no breaking migration: it POPULATES the table it inherited. Each ingested event is written in its OWN transaction (AD-6 — the ≤1s durability bound the WAL/synchronous=NORMAL substrate already guarantees applies per-event). "Without double-counting" is the REPLAY guarantee: a self-reporting agent may re-send a batch (the FR-19 "delayed batches reconcile … without double-counting" consequence + UJ-1's batch-reconcile edge case), so ingestion MUST be idempotent on a stable per-event key (record the key as a Decision — RECOMMENDED a (run_id, sequence) monotonic ordinal the agent supplies, so a re-delivered event is recognized and skipped, NOT re-inserted).
ac2: AC-B (verbatim — a Run is starting→next terminal; per-run totals reflect it). And a Run is delimited exactly as the span from starting to the next terminal state, and per-run totals reflect it. Per AD-7's Run definition (verbatim: "the span from a starting transition to the next terminal state (stopped/failed) of that Agent Instance"). At each starting transition the supervisor MINTS a fresh Run id (record the derivation — RECOMMENDED a monotonic-time-plus-nonce or a per-instance counter; it must be unique per run and stable for that run's lifetime) and stamps it on every UsageEvent ingested during that Run. A per-run total is the sum over usage_events scoped to (instance_id, run_id); the cumulative total is the sum over all of the instance's rows. Restart-Policy restarts (story 1-6) each cross starting again, so a restarted instance opens a NEW Run with its own id — per-run totals never bleed across a crash/restart boundary. (Note: "Run" is absent from the PRD Glossary — the spine flags this as a PRD open item; this story treats AD-7's definition as authoritative.)
ac3: AC-C (verbatim — the active Metering Source is visible in Fleet listing detail). And the active Metering Source is visible in Fleet listing detail. The Metering Source is ALREADY resolved at registration (FR-19 hard line, story 1-3) and persisted on the registry row (RegistryInstance::metering_source: String), and Story 1.7's Fleet listing already reads per-instance detail. 3-1 SURFACES it: the metering_source appears in kt agent list/show detail (human + --json) alongside the now-real usage totals. This is a read-surfacing of state that already exists — no new resolution logic.

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md
