+++
id = "int-y598vq"
kind = "intent"
title = "Item 32: the reroute-off and release qualifier, reroute --off's words and the dispositions doc comments say what is true"
created = "2026-12-12"
supersedes = ["int-jf9y6t"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs"]
tags = ["runs", "bug", "status-done"]
+++

Problem: Three slips in what Hekma says. (1) On a `release` or `reroute --off` of a Run whose own Run Key was revoked, the qualifier ends "calls made later with a new Run Key are not held", which is false while a hold still stands on the Run or on a Run above it. (2) `hekma reroute <run> --off` prints "was already rerouted; nothing changed" when no reroute was stored and "rerouted" when it cleared one. (3) The module header and the `gate()` comment in dispositions.rs say an `observed` Run holds no Lease, but it holds one that is only a heartbeat.

Acceptance checks:
ac1: A `reroute --off` or `release` on a Run whose own Run Key was revoked names every hold or pause that still stands after the verb, on it, on a Run above it, or on the agent hosting it, and what lifts each (`hekma release <run>`, `hekma agent resume <agent>`): calls made later with a new Run Key are held by them. With none standing, it says no Operator hold or agent pause parks those calls, and claims nothing of a budget `pause`. Its `--dry-run` says the same as the act, and a set `release` or `reroute --off` words each Run's answer once every Run of the set has acted.
ac2: `hekma reroute <run> --off` says the Run's own reroute was cleared when one was stored, and that the Run had no reroute of its own when none was; when a Run above still reroutes it, the answer names that Run and `hekma reroute <that Run> --off`. It never says "already rerouted" or "rerouted" for `--off`, alone or in a set.
ac3: `gate()`'s doc comment and the module header of the dispositions module state that the Lease an `observed` Run holds does not count, being only a heartbeat.
ac4: CHANGELOG and RELEASE_NOTES say it, with no planning ids.
