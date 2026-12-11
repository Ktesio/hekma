+++
id = "int-dpc6bh"
kind = "intent"
title = "Item 31: the release and reroute-off qualifier of an observed Run says its Lease is a heartbeat and does not claim a..."
created = "2026-12-11"
supersedes = ["int-6cv5ce"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs"]
tags = ["runs", "bug", "status-done"]
+++

...Run Key it never had

Problem: on a Run that reaches the metering proxy by nothing now, `release` and `reroute --off` answer a qualifier saying the Run "reaches the metering proxy by no wire path, Lease or active Run Key now" and that "any call still parked there was made with a Run Key since revoked". An `observed` Run holds a Lease (its telemetry's heartbeat, or its endpoint announce's), and a telemetry-only observed Run, like a Run opened without a Run Key, never held a key of its own. Docs-port item 31, point 2.

Acceptance checks:
ac1: On an observed Run the qualifier never says it has no Lease: it says the Lease an observed Run holds is only a heartbeat; other Runs keep "no wire path, Lease or active Run Key now".
ac2: A Run that never held a Run Key (an observed Run known only from its telemetry, a Run opened without one) is not told a parked call was made with its Run Key: the qualifier says a call still parked there can only be one a Run beneath it made with a Run Key since revoked; a Run whose own key was revoked keeps the revoked-key sentence.
ac3: CHANGELOG and RELEASE_NOTES say it; no planning ids.
