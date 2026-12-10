+++
id = "dec-4bd416"
kind = "decision"
title = "The disposition gate: only verbs that start parking need a way to the proxy, counted over the Run and the Runs..."
created = "2026-12-09"
links = ["depends_on:int-n64eqj"]
supersedes = ["dec-73s5jf"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/verbs.rs"]
tags = ["runs"]
source = "int-n64eqj review fixes, 2026-12-09"
+++

...beneath, observed Runs by key only, no-wire Runs qualified

Replaces dec-73s5jf after the two-pass review of item 28.1.

- hold, reject and reroute --via need a call to act on: the Run, or any open Run beneath it, reaches the proxy (wire path, Lease or active Run Key), since each applies to every open Run beneath its Run. release and reroute --off only clear stored reasons and are never refused for reach: a key can be revoked (run revoke-keys, an exposed key, a crashed agent) while calls stay parked and the Run stays held, and the sweep never ends a held Run.
- An observed Run counts only with a wire path or an active Run Key, not by its telemetry Lease (a hold would park nothing of it). This narrows the Operator's ruling ("wire path, Lease or Run Key") and is put to Islam to ratify. hold_beneath and the sweep's parked read still count that Lease; the difference only holds a telemetry child of a held parent (spared by the sweep, calls never parked) and is left.
- A Run with no wire path is reached only by calls made through the proxy with its Run Key (ProxyReach::ByRunKey): the verb cells for supervised (no wire) and announced (no wire) are Qualified, every answer (CLI, Control API qualifier, still_parked) says calls sent straight to a provider are not held.
- Refusals name the case (opened without a key, key revoked, observed telemetry-only) and the way out. --dry-run plans through Engine::plan_disposition, including the reroute target.
- Not changed: the lifecycle verbs on a Run with no process (agent pause|resume|stop|drain <run id>, disposition_for) still need a wire path (deferred-work ledger).
