+++
id = "int-qa7h77"
kind = "intent"
title = "Inbound OTLP and `observed` Runs: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-23-3-inbound-otlp-and-observed-runs.md@Tasks & Acceptance (2)/#ec8df525"
+++

Part of: Inbound OTLP and `observed` Runs

Acceptance checks:
ac12: Given an upgrade from a v20 (or next-numbered) state directory, then user_version is 21, telemetry_counters exists, no existing Run's status, depth, labels or usage changed at upgrade, and an older binary refuses the directory; given a kill -9 of the Service Host between two posts, then after restart the stored counters still hold the last values and the next post's delta is computed from them — no double count, no loss beyond the unacked batch.
ac13: Given a sentinel string placed in every part of an inbound batch this spec does not consume (other metric names and families, scope metadata, descriptions, units, unknown resource attributes) and a sentinel hk_ann_ in the Authorization header, then after accept → skip → refuse legs, the raw bytes of state.db (+ -wal/-shm), the calls store, logs, events, the outbox, SSE, every response body and --json document contain neither sentinel, and no client-supplied string becomes a label, key or log value (AD-28's "nothing else is stored"; R1.15 extended with the intake legs).
ac14: Given the credential of binding A posting batches, then every identity it claims is in binding:A's namespace and carries A's bound labels — no attribute or body field can move a claim into another binding's namespace or another Run (the credential fixes the namespace; a class never acts on another Run).
ac15: Given telemetry-reported usage priced, then rows resolve a Rate exactly as 23-1's wire-Run rows do (the Run's Policy flat Rate, else the default Policy's model-keyed entry for the point's gen_ai.request.model attribute when present — read for pricing only, never stored — else unpriced with the unpriced-model Anomaly where a Cost Cap is set), totals equal the ledger, and no retroactive repricing.
ac16: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed with the security review's §7.1/§7.6/§7.9 and this spec's threat list) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-3-inbound-otlp-and-observed-runs.md (line 54)
