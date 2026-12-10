+++
id = "dec-kpmqmw"
kind = "decision"
title = "The disposition gate: only verbs that start parking need a way to the proxy, counted over the Run and the Runs..."
created = "2026-12-09"
links = ["depends_on:int-ryzd95"]
supersedes = ["dec-4bd416"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/verbs.rs"]
tags = ["runs"]
source = "int-ryzd95 verify fixes, 2026-12-09"
+++

...beneath, observed Runs by key only (ratified), no-wire Runs qualified

Replaces dec-4bd416 after the verifier's pass on item 28.1; the rest of that decision stands.

- Ratified: Islam said "Yes, keep refusing" on 2026-12-09 to the narrowing of his ruling that an `observed` Run counts only with a wire path or an active Run Key, not by the Lease its telemetry gives it (a hold would park nothing of it). The PRD note records the ratification.
- hold, reject and reroute --via need a call to act on: the Run, or any open Run beneath it, reaches the proxy (wire path, Lease or active Run Key). The Runs-beneath check is one read (RunRecords::any_open_descendant_reaches_proxy), capped at the nesting depth. release and reroute --off only clear stored reasons and are never refused for reach; a key can be revoked while calls stay parked and the Run stays held.
- On such a release, a call still parked was made with a key since revoked, so the proxy refuses it (401 hekma_credential_revoked) when released; the answer says so (it does not say the calls are let through).
- A Run with no wire path is reached only by calls made through the proxy with its Run Key (ProxyReach::ByRunKey): the no-wire cells are Qualified; every answer, the dry-run plan included, carries the qualifier; still_parked is worded the same way.
- Refusals name the case and a way out that fits the Run: `hekma run open --print-key` for an opened Run; for an agent's own Run, hold it once the agent has a Run Key again, or pause the agent.
- The observed cell reads: hold, reject and reroute --via fail fast unless it holds a Run Key; release and reroute --off only clear what is stored.
- Left alone: hold_beneath and the sweep's parked read still count an observed child's telemetry Lease (a status difference only); the lifecycle verbs on a Run with no process (disposition_for) still need a wire path.
