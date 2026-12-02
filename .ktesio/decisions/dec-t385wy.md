+++
id = "dec-t385wy"
kind = "decision"
title = "Inbound OTLP also reads the cumulative histogram form of gen_ai.client.token_usage, by its sum"
created = "2026-12-01"
paths = ["crates/hekma-host/src/otlp/intake.rs"]
tags = ["docs-port-findings"]
+++

The receiver read only the SUM form of `gen_ai.client.token_usage` with `asInt` values. The OpenTelemetry GenAI semantic conventions define the metric as a HISTOGRAM, so a conforming client's tokens were skipped.

Ruling (code): the receiver reads two forms, each only when its `aggregationTemporality` is cumulative (`2`, or the string `AGGREGATION_TEMPORALITY_CUMULATIVE`):
- a HISTOGRAM: each data point's `sum` (the running total of the observations), keyed by the point's `gen_ai.token.type`. `count` is read for one rule only: a point with no `sum` and `count` 0 is a total of 0; no `sum` and any other `count` is skipped. Buckets, bounds, min and max are never read.
- a SUM: `asInt`, else `asDouble`.

`asDouble` and a histogram's `sum` are doubles, tokens are whole. A value is read only when it is a finite whole number in 0..=2^53 (the largest range a double holds exactly): `1200.0` and the string `"1500"` read; `1200.5`, negatives, `NaN`, `Infinity`, anything past 2^53 and non-numbers are skipped and counted like any unreadable point. Rounding was rejected: a fractional token total means the client is counting something else, and the skip is visible in `partialSuccess` where a rounded number would be a quiet guess. If both `asInt` and `asDouble` are set, `asInt` wins.

Delta comes through the same stored previous point: the histogram's `sum`, summed over the batch's points of one token type, goes into the same `TelemetryPoint` as a sum's value, so the existing diff, re-base on a lower total, per-batch cap (64 points) and wire-Run skip apply unchanged. Pinned by unit tables in `otlp/intake/tests.rs` and by `the_otlp_intake_reads_the_histogram_form_and_skips_delta_series` over HTTP (first total, increase, repeat, re-base, fractional skip, delta skip).

Hekma's own exporter is not an input to this: it has no `hekma.run.external_id`.
