+++
id = "dec-ccpc9s"
kind = "decision"
title = "OTLP exporter writes aggregationTemporality 2 (cumulative) on sums and histograms, v1 and v2"
created = "2026-12-01"
paths = ["crates/hekma-host/src/otlp/payload.rs", "crates/hekma-host/src/otlp/v2.rs"]
tags = ["docs-port-findings"]
+++

The OTLP exporter wrote `aggregationTemporality: 1` on every sum and omitted the field on every histogram. In the OTLP proto the enum is UNSPECIFIED = 0, DELTA = 1, CUMULATIVE = 2, so a collector that honours the field read Hekma's running totals as deltas, and read the token histogram as unspecified.

Ruling (code): `AGGREGATION_TEMPORALITY_CUMULATIVE` is `2`, and both sums and histograms carry it, in v1 and v2. Gauges carry none. Pinned by two wire-JSON tests (`every_v1_sum_and_histogram_says_cumulative_two_on_the_wire`, `every_v2_sum_and_histogram_says_cumulative_two_on_the_wire`) that spell the number 2 out instead of importing the constant.

Why histograms too: the finding named sums only, but a histogram with no temporality is UNSPECIFIED, which the proto says a producer must not write and which some collectors refuse. Every Hekma histogram is a running total since the host started, so saying `2` is the same correction. It is additive on the wire.

The exporter is unreleased (the v0.11.0 tag has no exporter), so the fix is folded into the existing Unreleased banners; no new release-surface entry beyond a bullet in each.
