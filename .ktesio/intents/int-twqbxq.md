+++
id = "int-twqbxq"
kind = "intent"
title = "3.1: Meter self-reported usage into one durable ledger"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md#7a831f4f"
+++

As an Operator, I want the engine to ingest the agent's own usage accounting into a per-instance Usage Ledger, so that consumption is tracked from day one. (FR-19 self-reported half)

Acceptance checks:
ac1: AC-A (verbatim — usage batches land append-only, one txn per event, no double-count). Given the mock adapter declaring self-reported and emitting usage batches when usage arrives (including a replayed batch) then UsageEvents land in th... (line 24)
ac2: AC-B (verbatim — a Run is starting→next terminal; per-run totals reflect it). And a Run is delimited exactly as the span from starting to the next terminal state, and per-run totals reflect it. Per AD-7's Run definition (verbatim: "t... (line 26)
ac3: AC-C (verbatim — the active Metering Source is visible in Fleet listing detail). And the active Metering Source is visible in Fleet listing detail. The Metering Source is ALREADY resolved at registration (FR-19 hard line, story 1-3) an... (line 28)
ac4: The UsageEvent domain type is the AD-7 minimum shape, and NOTHING more (AC-A). A UsageEvent struct in the engine domain (record the module — RECOMMENDED domain::usage or domain::metering) carrying exactly {instance id (or InstanceName)... (line 32)
ac5: The MeteringSource ingestion port + a v1 self-reported impl (AC-A — AD-7, AD-1). Introduce the MeteringSource ingestion port (the AD-1 side port ports/mod.rs reserves, distinct from the ktesio-adapter-api::MeteringSource *enum* that me... (line 34)
ac6: The self-reported channel: how the agent's usage reaches the engine (AC-A — the mechanism, AD-12). Record PRECISELY (as the load-bearing Decision of this story) HOW a self-reported agent conveys usage to the engine. The adapter contrac... (line 36)
ac7: Append-only record_usage_event + usage reads on StateStore, one txn per event (AC-A, AC-B — AD-6). Extend the StateStore port ADDITIVELY (its doc already promises "usage-event writes" are added later) with: (a) record_usage_event(&self... (line 38)
ac8: The ledger commit path is ONE choke point, evaluator-ready but evaluator-free (AC-A — AD-7 forward seam). AD-7 mandates the pipeline MeteringSource → UsageEvent → ledger transaction → BudgetEvaluator (inside the same commit path)... (line 40)
ac9: The AgentAdapter usage-reporting contract addition + its CONTRACT_VERSION bump (AC-A — AD-2/AD-3, FR-27/FR-30). The AgentAdapter trait (in ktesio-adapter-api) today has metering_source() but NO usage-reporting surface. 3-1 adds the con... (line 42)
ac10: Usage rides the AD-14 event schema as a usage update (AC-A — AD-14, forward seam for FR-33). AD-14 lists "usage updates" among the versioned event structs the subscription API + kt --json share. 3-1 SHOULD emit a usage-update event whe... (line 44)
ac11: usage in Fleet detail becomes real; the Epic-1 None seed is retired (AC-C, AC-B). FleetEntry.usage is None today (the "honest Epic-1 metering seed"). 3-1 makes it a real per-instance total (record the shape — RECOMMENDED cumulative inp... (line 46)
ac12: Output discipline + honest scoping notes (AD-12, NFR-5, NFR-7 — the forward-reference hygiene). Usage totals + the Metering Source ride STDOUT (the kt agent list/show table / the --json document); the malformed-usage-line diagnostic (A... (line 48)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-1-meter-self-reported-usage-into-one-durable-ledger.md
