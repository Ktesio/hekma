+++
id = "int-wejbxa"
kind = "intent"
title = "Item 29: the sweep records cause idle, not lease-expired, for a silent Run that holds no Lease"
created = "2026-12-11"
supersedes = ["int-18ddq3"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs", "docs/runs.md", "docs/announce.md", "docs/control-api.md"]
tags = ["docs-port-findings", "runs", "bug", "status-done"]
+++

Problem: the sweep marks `silent` both a Run whose Lease lapsed and a Run that holds no Lease and had no traffic for the idle window, and records the cause `lease-expired` for both. A plain proxy client that was never meant to send a heartbeat is reported as having lost its Lease, on the `status-changed` event and in its export. Reported as docs-port item 29, point 6. Islam ruled on 2026-12-10: record `idle` for a Run with no Lease. No release has Runs, so the cause can be changed now.

Acceptance checks:
ac1: Given a Run that holds no Lease (a wire Run under either sweep scope, an opened child under `wire-and-children`), when the sweep marks it `silent`, then the `status-changed` event's cause is `idle` and it still carries the `going-silent` Anomaly and `silent_ends_at`.
ac2: Given a Run that holds a Lease that lapsed (an announced Run, or a wire Run a heartbeat granted one, idle or not), when the sweep marks it `silent`, then the cause is `lease-expired`.
ac3: The other sweep causes (`silent-window`, `kept-by-child`, `parent-ended`) and the moves the sweep makes are unchanged: nothing reads the cause of a silent mark to decide anything.
ac4: docs/runs.md, docs/announce.md and docs/control-api.md name both causes; CHANGELOG.md, docs/RELEASE_NOTES.md and the deferred-work ledger carry a line; fmt, clippy, targeted tests and check_docs pass.
