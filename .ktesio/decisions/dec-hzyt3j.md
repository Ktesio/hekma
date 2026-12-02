+++
id = "dec-hzyt3j"
kind = "decision"
title = "hekma.run.anomalies seeds a Run's flags from its first event after a restart instead of counting them"
created = "2026-12-01"
paths = ["crates/hekma-host/src/otlp/v2.rs", "docs/telemetry.md"]
tags = ["docs-port-findings"]
+++

Finding: `hekma.run.anomalies` diffs a Run's flags against the flags the exporter has seen since it started, so the first `run` event after a host restart counted every flag the Run already had, against the documented "+1 each time a Run gains an Anomaly flag".

Ruling (code): the exporter seeds its memory from the first event it sees for a Run without counting it. Two failing-first tests in `otlp/v2/tests.rs`: `a_run_first_seen_after_a_restart_does_not_count_the_flags_it_already_had` and `a_run_the_exporter_watched_from_its_creation_counts_every_flag_it_gains`.

Rules:
- A Run first seen in its `created` event had no flags before it: every flag it carries is a gain (the exporter watched it happen).
- Any other first sight is a seed: the flags are remembered and none counted. This is what a restart does to every open Run.
- Every open Run is now remembered, including a Run with no flags (a Run with no entry means "not seen yet"; storing only flagged Runs cannot tell a Run that gained its first flag from a Run that existed before the restart). An `ended` event forgets the Run. This changes the memory profile recorded in deferred-work (it grew with open Runs carrying a flag; it now grows with open Runs seen); the Run-scale benchmark trigger there stands.

Known cost, accepted: a flag gained in the very event that first shows a Run to the exporter (a Run created before the restart that gains a flag as its first observed event) is not counted, because a Run event carries the flags after the change, not before it. The undercount is at most one flag per Run per restart; the over-count it replaces was every flag of every open Run at every restart. Stated in docs/telemetry.md. A `prior_anomalies` field on the Run event would remove it; not added here (event schema).

Observation, not changed: the stored form and the OTLP `hekma.anomaly` value of `UnscentedCall` is `unscented`, while a `run` event's `anomalies` array serializes the variant as `unscented-call`. The docs say `unscented` everywhere. Worth one spelling.
