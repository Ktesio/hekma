+++
id = "dec-d8y405"
kind = "decision"
title = "Inbound OTLP: an out-of-order older batch counts again (documented, not fixed); a post with no readable point renews..."
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/runs/telemetry.rs", "docs/telemetry.md"]
tags = ["docs-port-findings"]
+++

...no Lease

Finding: docs/telemetry.md said every post renews the Lease and a retry is always safe. Two corrections, one of them a ruling.

Lease (docs): a post renews the Lease of each Run it names a readable token-usage point for (a repeated total and a Run the proxy meters included). A post with no readable point renews nothing: `read_batch` hands the engine only identities that kept a point. Pinned by `the_otlp_intake_renews_a_lease_only_for_a_run_with_a_readable_point`. Not changed: a client that exports other metrics only is not "alive" to Hekma, which is consistent with the receiver reading nothing else.

Retry (intended, docs): an older batch delivered after a newer one carries a lower total, and `delta` reads a lower total as a client restart (re-base: the new total is the increase), so its tokens count again. This is not fixed in code. The stored previous total alone cannot tell a stale batch from a restart; telling them apart needs the series' `startTimeUnixNano` and the point's `timeUnixNano` stored beside it (a restart changes the start time; a stale batch keeps it and has an older observation time), which is a one-way `telemetry_counters` schema change in metering code. The error direction is an over-count (an earlier breach), not a lost count, and it needs out-of-order delivery, which a single in-order exporter does not produce. So: documented in docs/telemetry.md ("Retries"), pinned by `an_older_batch_arriving_after_a_newer_one_reads_as_a_restart_and_counts_again`, and left for a schema step if a real deployment shows reordering. A retry after a `503` and a re-sent batch stay safe, as before.
