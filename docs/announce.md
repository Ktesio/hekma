---
title: "Announce and Leases"
description: "A client Hekma did not start tells Hekma who it is: an announce header on its first proxied call, or a Control API endpoint. Announced Runs hold a Lease; quiet Runs go silent and end."
---

# Announce and Leases

> **On main, not yet released.** Announce and Leases ship with the next release, and so does the OpenTelemetry channel. The CrewAI and LangGraph helpers are still planned; see [Status and roadmap](https://hekma.ktesio.dev/docs/status/#roadmap).

> This page mirrors [hekma.ktesio.dev/docs/announce/](https://hekma.ktesio.dev/docs/announce/), where it is kept current.

A framework or plain client that Hekma did not start can still be a [Run](runs.md) of its own. It **announces** an identity, an external id of its choosing such as a job id, and Hekma gives that identity one Run, its own budgets, and a [Run Key](run-keys.md). An announced Run holds a **Lease**, its claim to be alive. A Run whose Lease lapses goes `silent`, and one that stays silent ends.

**Announcing tells Hekma who is calling. It is not authentication: on this machine any process can announce.** Announcing gives a client an identity to budget, list and fence. It does not decide who may reach a model provider. Possession of a Run Key is what binds later calls to the Run.

## Three channels, one identity

| Channel | How | What comes back |
|---|---|---|
| The announce header | `x-hekma-announce: <id>` on a call through the [metering proxy](metering-proxy.md) | On the first claim, the Run Key and refresh credential in the `x-hekma-run-key` and `x-hekma-refresh` response headers |
| The announce endpoint | `POST /v0/runs/announce` on the [Control API](control-api.md#announce-and-heartbeat), under a binding's announce credential | `201` with the Run and its Run Key and refresh credential, or `200` with the renewed Run |
| OpenTelemetry | `POST /v1/metrics` with the resource attribute `hekma.run.external_id`, under a binding's announce credential ([inbound telemetry](telemetry.md#inbound-telemetry-v1metrics)) | Nothing: it creates or renews an `observed` Run and its Lease, and never issues a Run Key |

All three channels claim the same identity, so a client discovered on the wire and announced later stays **one Run**:

- **Beneath a binding,** an announce claims `<id>` in that binding's namespace, the same one an `x-hekma-run` split uses. The Run carries the binding's labels as bound labels, so Policies select it, and the announce's `x-hekma-labels` (or the endpoint's `labels`) as Caller labels.
- **Beneath a Run Key or a Run route,** an announce on the header channel names a **child** Run of that Run. Its usage rolls up to the parent, every ancestor's ceilings apply, and the parent's `block` fences it.

An announce beneath a binding with no labels still claims its own Run. Unlike a hint there, it is never ignored, because it issues a Run Key. An announce and an `x-hekma-run` hint on the same call: the announce wins.

### Shown once, issued once

A Run Key and refresh credential are issued **only when an announce creates the Run**. Announcing an identity whose Run is open again renews its Lease and replaces its Caller labels with the ones sent (an announce with none clears them), and issues nothing. A key revoked with `hekma run revoke-keys` therefore stays revoked: announcing again does not bring it back. A client that lost its pair trades its refresh credential for a new one (`POST /v0/runs/refresh`), or closes the Run and announces again.

The credentials are shown once, are not stored, and appear in no read route, event, log or `--json` document. A response that carries them is marked `cache-control: no-store`. Keep them somewhere safe.

### Which key can carry custody

A Run Key from the announce endpoint was issued against a credential, so it can draw on [key custody](run-keys.md#key-custody-preview--not-yet-supported) the way a supervised agent's key does. A Run Key from the announce header was issued to whoever sent the header, so it never draws custody: in `x-hekma-run-key` it names the Run and the call goes out with the client's own provider key, and in the API-key slot it is refused `400 hekma_custody_unavailable`.

### Scent-Check

Every unscented call with a valid `x-hekma-announce` header is **served** under every [Scent-Check Mode](run-keys.md#scent-check-modes), `enforce` included, on a binding route or a Run route, whether it creates the Run or re-announces an open identity: announcing is how a client obtains the identity the mode asks for. Past the 1,000-Run cap, or when the claim cannot be made, the call falls back to the binding or the parent Run and is still served, with nothing issued. Under `enforce` it raises no `unscented` Anomaly and is counted only as `served`; under `shadow` the Run it lands on carries the `unscented` Anomaly until a Policy change clears it. The Run's later calls that present its Run Key count as scented.

## The announce header, step by step

1. Create a binding for the client (once), and point its base URL at it:

   ```bash
   hekma binding create openai --prefix /openai --upstream https://api.openai.com/v1 --label team=core
   ```

2. On the client's first call, send the header. A job id makes a good identity:

   ```bash
   curl -sS -D - http://127.0.0.1:8400/openai/chat/completions \
     -H "authorization: Bearer $OPENAI_API_KEY" \
     -H "x-hekma-announce: nightly-report-2026-11-13" \
     -H "x-hekma-labels: step=draft" \
     -H "content-type: application/json" \
     -d '{"model":"gpt-4o-mini","messages":[{"role":"user","content":"hi"}]}'
   ```

   The call is served as usual. On this first claim its response also carries `x-hekma-run-key: hk_run_…` and `x-hekma-refresh: hk_ref_…`. These headers ride whatever status the call answers, a `402` from a fenced parent included.

3. Send `x-hekma-run-key` with the Run Key on the client's later calls, and drop the announce header. Each call renews the Lease.

`hekma ps` lists the Run once it needs you, and `hekma run show <run id>` shows its LEASE and LAST SEEN lines.

## The announce endpoint

Issue the binding's announce credential once, as the Operator:

```bash
hekma binding credential issue openai --class announce
```

Then the client announces without making a model call. The examples use a Control API on `127.0.0.1:8477` (`hekma serve --listen`); a client on the same machine can use the local endpoint, whose address is in `<state dir>/control.json`.

```bash
curl -sS http://127.0.0.1:8477/v0/runs/announce \
  -H "authorization: Bearer $HEKMA_ANNOUNCE_CREDENTIAL" \
  -H "content-type: application/json" \
  -d '{"external_id": "nightly-report-2026-11-13", "labels": {"step": "draft"}}'
```

A new identity answers `201`: the Run at depth `observed` (it has made no call yet) with `lease_expires_at` set, and `credentials` (`run_key`, `refresh_credential` and their token ids) once. An identity whose Run is open answers `200` with the renewed Run and no credentials. An announce credential announces only in its own binding's namespace, and heartbeats or closes only the Runs it created.

The Run moves to depth `announced` on its first call through the proxy.

## Leases and the windows

An announced Run holds a **Lease**. Any call the proxy attributes to the Run renews it, a refused one included (a client still trying is alive), and so does a heartbeat:

```bash
curl -sS -X POST http://127.0.0.1:8477/v0/runs/<run id>/heartbeat \
  -H "authorization: Bearer $HEKMA_RUN_KEY"
```

A heartbeat answers `204`. The Run's own Run Key (or an ancestor's) and the announce credential that created it may heartbeat it. A heartbeat on a Run that has ended answers `409 run-ended`: announce again to start a new Run. A heartbeat renews the Lease a Run holds and grants one to a wire Run that held none; a child opened with `hekma run open` holds none and is granted none, its heartbeat is recorded as activity only. With the ended Run's own Run Key it answers `401 credential-revoked` instead, because ending a Run revokes its keys first. The operator bearer may not announce or heartbeat (`403 forbidden`).

Runs that hold no Lease (a binding's Run, a split or hint child, the unattributed Run) follow their traffic instead.

| Window | Default | What happens |
|---|---|---|
| Lease | 60 seconds | Extended by every attributed call and every heartbeat |
| Inactivity (wire Runs with no Lease) | 15 minutes | No traffic for this long: the Run is marked `silent` (cause `idle`) |
| Silent window | 60 minutes | `silent` for this long: the Run ends with cause `silent-window` |
| Sweep | every 5 seconds | How often the Service Host checks |

**Silence never stops a Run.** A `silent` Run's next call is served as usual, and its budgets, labels and keys are untouched. Its next call or heartbeat brings it back to `active`. A Run that stays silent through the silent window ends: its keys are revoked at once, and its identity's next announce or call creates a new Run. The unattributed Run and a binding's Run end this way too, and come back with the next call.

<a id="going-silent"></a>**A silent Run says when it will end.** The sweep marks a Run `silent` together with the `going-silent` Anomaly, and the `status-changed` event's cause says why: `lease-expired` for a Run whose Lease lapsed, `idle` for a Run that holds no Lease and had no call or heartbeat for the idle window. That event also carries `silent_ends_at`: the time it ends if nothing renews it (the marking plus the silent window). `hekma ps` lists the Anomaly and prints a note with that time, `hekma run show` prints it as ENDS, Run documents carry `silent_ends_at`, and `hekma.run.anomalies` counts the flag under `hekma.anomaly=going-silent` ([telemetry](telemetry.md)). A call, a heartbeat or a renewal brings the Run back to `active` and clears the Anomaly. There is no warning before the Run goes silent. A Run the sweep [keeps because of a Run beneath it](#kept-runs) names no end time. An ended Run keeps no `going-silent` flag, and neither does a silent Run that is put on hold.

**Only some Runs are swept.** A process-owning Run (a supervised agent) is never swept: its process is its heartbeat, and its Run ends when the process does. Of the Runs that hold no Lease, only **wire Runs** (depth `wire`: a binding's Run, a split, a hint child, the unattributed Run) are marked silent for inactivity by default. A child Run opened with `hekma run open` or `POST /v0/runs` has no Lease, is not swept by default, and ends when it is closed, or when any Run above it ends ([when a Run ends](runs.md#parent-runs)); under the `wire-and-children` scope it is swept like a wire Run, marked silent after the idle window without a call or heartbeat (counted from when it was opened until the first one). A Run that holds a Lease is marked silent when the Lease lapses, whatever its depth.

<a id="held-runs"></a>**A held or paused Run is never swept.** While an Operator's hold or pause, or a breach latched under `pause`, stands on a Run or on any Run above it, the sweep neither marks that Run silent nor ends it, however long its calls wait (beneath a hold or a breach's `pause`, a Run that can never reach the proxy is swept as usual; a `pause` latched on an agent's own Run covers every Run inside the agent until a resume of the agent it paused lifts it (a raised or cleared ceiling drops the breach but leaves that agent paused, its calls parked until the resume); where the budget could not pause the agent, until the ceiling is raised or cleared): a pause set by you or by a budget lasts until someone lifts it. Holding a Run also sets the open Runs beneath it `held`, silent ones included, except a Run that can never send a call through the metering proxy (no wire path, no Lease and no Run Key): the hold cannot park its calls, so it is not held and is swept as usual. Pausing a supervised agent sets every open Run inside it `held`, silent ones included, whatever it can reach, because the agent is paused. An endpoint-announced Run is held and spared like the others, even before its first call has closed. Once released (`hekma release`, `hekma agent resume`, or a raised or reset ceiling), the Run is swept again from a fresh idle window that starts at the release, so a Run parked for hours is not marked silent at the next tick. The release counts as its last activity, and a Lease that lapsed while the Run's calls waited is renewed for one Lease term from the release. Ending a held Run ends every Run beneath it, held or not, as any end does. An agent's pause also parks the calls of the Runs inside it at the metering proxy until the agent resumes ([an agent's pause](metering-proxy.md#agent-pause)).

<a id="kept-runs"></a>**A Run with work beneath it is not swept.** Ending a Run ends every Run beneath it ([when a Run ends](runs.md#parent-runs)), so the sweep neither marks a Run `silent` nor ends it while any open Run beneath it, at any depth, has had a call or heartbeat within the idle window (being opened counts as the first), holds a Lease that has not lapsed, or is held or paused. A Run already `silent` when that happens returns to `active` (cause `kept-by-child`) at the next sweep tick (one pass returns at most 500, so more wait for the following ticks); one whose own calls are held or parked stays `silent`, and the sweep does not end it while they are. For example, a CI job announced as `nightly` opens a child `tests` and every model call uses the key of `tests`: `nightly` stays open as long as `tests` keeps calling. Once everything beneath is quiet, the Run is swept as usual, and its end takes the Runs beneath. A call counts when it finishes, so one single call longer than the idle and silent windows together (75 minutes by default) does not keep its parent. A heartbeat costs nothing, so whoever holds a key for a Run beneath can keep every Run above it open. A `close`, a `stop` or `drain`, and a removed binding end the Runs beneath whatever they are doing.

<a id="sweep-settings"></a>**The sweep is an Operator setting**, not a Policy limit. `hekma run sweep` shows it and changes it ([commands](commands.md#hekma-run-sweep---scope-scope---idle-secs-seconds---silent-secs-seconds---json)): the idle window (default 900 seconds), the silent window (default 3,600 seconds) and the scope, `wire` (the default) or `wire-and-children`, which also sweeps the opened child Runs that hold no Lease (a call or a heartbeat keeps one alive). A window must be between the sweep interval (5 seconds) and 30 days. A change is stored in the state directory and the sweeper reads it at its next tick, within 5 seconds: Runs already `silent` end by the new silent window from then on. A silent Run that falls outside a narrowed scope still ends: only the inactivity pass is scoped. A Host embedding the engine sets the starting values in `MeteringProxyOptions.leases` (see [Running Hekma as a Host](hosting.md#leases-and-the-sweeper)); a stored setting wins over them.

## Closing an announced Run

A Run that is done says so by closing itself, with its own Run Key or the announce credential that created it:

```bash
curl -sS -X POST http://127.0.0.1:8477/v0/runs/<run id>/close \
  -H "authorization: Bearer $HEKMA_RUN_KEY"
```

The Run ends with cause `closed` and its keys are revoked, and every Run beneath it ends too (cause `parent-ended`). `lease_expires_at` stays on its record, and `hekma run show` still prints it.

## Limits

- An external id is 1 to 128 visible ASCII characters. An announce carries at most 16 Caller labels. A Caller label on a key the binding sets is refused (`label-bound`). These limits are the endpoint's. The header channel is more lenient: it ignores an announce id that is not valid, drops the whole `x-hekma-labels` set when any item is malformed, repeated or past the 16-label limit, and, when the claim cannot be made (a Caller label on a bound key, or a full binding), leaves the call on its parent or binding Run instead of refusing it.
- A binding holds at most 1,000 open announced or split Runs. A Caller (an open, an announce or a parent hint, an agent's own included) adds no Run once the Run's whole subtree holds 1,000 open Runs, however they were opened. Past either cap the endpoint answers `409 too-many-children`. The header channel keeps the call on the parent or binding Run, notes it once a minute, and issues nothing. The Operator and a Host are not refused, but their Runs count.
- Anyone on this machine can announce any identity that is not open, and announcing an open identity updates its Caller labels. Treat Caller labels as the client's word, not yours: only bound labels select Policies.

## Read next

- [Runs, Control Depth, ps and top](runs.md)
- [Run Keys and key custody](run-keys.md)
- [The metering proxy](metering-proxy.md)
- [Control API](control-api.md#announce-and-heartbeat)
