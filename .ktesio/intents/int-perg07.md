+++
id = "int-perg07"
kind = "intent"
title = "Item 30: a refused hold on an observed Run does not claim it has no Lease, and the way out names the verb typed"
created = "2026-12-11"
supersedes = ["int-epmfjm"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs"]
tags = ["runs", "bug", "status-done"]
+++

Problem: the refusal of an observed Run says "it has no wire path, no Lease and no active Run Key" though such a Run holds a Lease (its telemetry's, or its endpoint announce's), which the gate does not count; on an agent's own Run whose key was revoked the way out reads "hold it once the agent has a Run Key again" for reject and reroute too. Docs-port item 30, point 5.

Acceptance checks:
ac1: The refusal of an observed Run never says "no Lease": it says the Lease an observed Run holds is only a heartbeat, true for a telemetry Run and for an endpoint announce whose key was revoked; other Runs keep the "no Lease" wording.
ac2: On an agent's own Run the way out names the verb typed (hold, reject or reroute), and reject suggests stopping the agent rather than pausing it.
ac3: CHANGELOG and RELEASE_NOTES say it; no planning ids.
