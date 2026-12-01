+++
id = "int-hzymw7"
kind = "intent"
title = "Pin the ghost breach-clear and the refused guarded write"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/runs/tests.rs", "crates/hekma-engine/src/store/sqlite.rs"]
tags = ["coverage"]
+++

Problem: two production arms in hekma-engine carry no test of their own —
`ops::clear_breach_anomaly` for a Run id with no row (the caller clears
best-effort once its last latch re-armed), and `in_immediate_txn` rolling
back a body that wrote a row and then refused on the long-lived connection.

Acceptance checks:
ac1: `cargo test -p hekma-engine --lib clearing_the_breach_anomaly_of_a_run_with_no_row_stages_nothing` passes — a clear for a Run id with no row answers Ok with nothing staged — no event, no snapshot entry, no note, no credential or key change — while a breached Run's clear still publishes one anomalies-changed event and one entry and leaves the Run anomaly-free.
ac2: `cargo test -p hekma-engine --lib a_refused_immediate_transaction_rolls_back_its_writes_and_leaves_the_connection_usable` passes — a refused immediate transaction returns its own refusal, undoes its write and leaves the connection in autocommit for the next guarded write.

Scope: tests only — crates/hekma-engine/src/domain/runs/tests.rs and
crates/hekma-engine/src/store/sqlite.rs (mod tests). No production change.
A third arm staged with this slice — the runs view's refusal of a stored
instance name the name rule fails — turned RED on main d3532400 (92bfb2f3
dropped the view's name check with the instance-keyed rollup): it is the
reproducer of issue #490, not a pin of current behaviour, and left the slice.
