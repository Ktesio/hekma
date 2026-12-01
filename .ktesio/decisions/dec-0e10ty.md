+++
id = "dec-0e10ty"
kind = "decision"
title = "Inbound OTLP reads cumulative series only; delta temporality stays skipped"
created = "2026-12-01"
paths = ["crates/hekma-host/src/otlp/intake.rs", "docs/telemetry.md"]
tags = ["docs-port-findings"]
+++

Question: does `POST /v1/metrics` read delta-temporality `gen_ai.client.token_usage` series too?

Ruling (intended, docs): no. Only cumulative series are read. A delta series, of either form, is skipped, counted in `partialSuccess`, and named there ("delta temporality included").

Why: the receiver's guarantee is that a batch is counted once. It holds that guarantee with a stored previous total per Run and token type (`telemetry_counters`), committed in the same transaction as the increase, so a re-sent batch diffs to zero and a retry after a `503` is safe. A delta batch carries only the increase, with nothing to diff against: a retry of the last batch looks exactly like new usage, so reading deltas would count the same tokens twice whenever a client or Collector retries. Hekma meters money against budgets, so it does not take that path. The honest alternatives are on the sender's side and are named in docs/telemetry.md: set the SDK's temporality preference to cumulative (`OTEL_EXPORTER_OTLP_METRICS_TEMPORALITY_PREFERENCE=cumulative`), or put a Collector with the `deltatocumulative` processor between the client and Hekma.

Revisit when: a delta-only client matters enough to design an idempotence key for it (for example a batch id the client controls); nothing in OTLP carries one today.

Unspecified temporality (`0` or absent) is skipped too: the proto says a producer must not write it, and a total of unknown meaning cannot be diffed.
