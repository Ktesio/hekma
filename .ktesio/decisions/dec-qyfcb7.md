+++
id = "dec-qyfcb7"
kind = "decision"
title = "hekma.run.anomalies: a first-sight event can hide all the flags gained in it, with or without a restart"
created = "2026-12-01"
supersedes = ["dec-hzyt3j"]
paths = ["crates/hekma-host/src/otlp/v2.rs", "docs/telemetry.md"]
tags = ["docs-port-findings", "unattended"]
+++

Supersedes dec-hzyt3j on one point: the size of the known undercount.

Unchanged: the exporter seeds a Run's flags from the first event it sees for the Run, without counting it, unless that event is the Run's `created` event (then every flag is a gain). Open Runs are remembered even with no flags; `ended` forgets. Tests: `a_run_first_seen_after_a_restart_does_not_count_the_flags_it_already_had`, `a_run_the_exporter_watched_from_its_creation_counts_every_flag_it_gains`. The memory profile note in deferred-work stands.

Corrected bound: dec-hzyt3j said the undercount is "at most one flag per Run per restart". That is wrong. A Run event carries the flags after the change, not before, so the first event the exporter sees for a Run can hide every flag gained in that single event (a Run that gains `depth-fallback` and `unpriced-model` together shows both, and none is counted). And it is not only a restart effect: any first sight is a seed, so a Run the exporter missed through a lagged event bus, or a Run created before the exporter subscribed, is seeded the same way. Later gains count. The over-count this replaces was every flag of every open Run at every restart.

docs/telemetry.md now says exactly that on the `hekma.run.anomalies` row. A `prior_anomalies` field on the Run event would remove the undercount (an event-schema addition, not made here); still an open question for Islam.

Spelling: the Anomaly's serde name is now `unscented` (alias `unscented-call`), so the observation in dec-hzyt3j about `unscented-call` is resolved.
