---
title: Control API (v0)
description: The HTTP/JSON surface served from `hekma serve` — the local endpoint the CLI routes through, the operator listener and its TLS rule, bearer auth, routes, the SSE and cursor-pull event contracts, and the v0 stability marker.
---

# Control API (v0)

The Service Host serves a local HTTP/JSON surface over the agents it
supervises: registration, lifecycle, configuration, budgets and usage (through
the Fleet row), input, memory, and live events. It requires a bearer token on
**every** route, and it is versioned `/v0` and marked **unstable** — the
surface freezes only after a second hosting platform validates it, so fields
and error wording are additive-only until then and may still change.

## The local endpoint (every serve)

Every `hekma serve` binds a **loopback local endpoint** — `127.0.0.1`, an
OS-chosen port, plain HTTP — and records it in `<state-dir>/control.json`:

```json
{
  "schema_version": 1,
  "pid": 4242,
  "addr": "127.0.0.1:53113",
  "token": "<64 hex digits>",
  "hekma_version": "0.13.0",
  "autostarted": false,
  "metering_proxy_url": "http://127.0.0.1:8400"
}
```

`metering_proxy_url` is where the shared [metering proxy](metering-proxy.md)
listens; it is left out when the proxy could not bind. A host that binds the
proxy beyond loopback adds `metering_proxy_public_url`, the address clients on
other machines use.

The `token` is a fresh 256-bit operator token minted from the OS random source
for each serve. The file is written owner-only (`0600` on Unix; on Windows it
inherits the state directory's ACL — the same trust boundary as
`secrets.toml`), written to a temporary file and renamed into place after the
bind, and removed when the API stops at shutdown. The host prints a
`local control endpoint on <addr> …` notice on stderr.

This is how the `hekma` CLI reaches the host that owns a state directory:
every `hekma agent` write is one call to this endpoint, and when no host
serves the directory the first write starts one in the background (see
[how the CLI reaches the Service Host](commands.md#how-the-cli-reaches-the-service-host)).
A host started that way is an **auto-started** host (`"autostarted": true`):
it serves only the local endpoint, ignores SIGHUP (closing the terminal does
not end it), and drains and exits once no agent is `starting`, `running`,
`paused` or `stopping` and no request has arrived for 30 seconds — or when
its state directory is deleted. An explicit `hekma serve` never idle-exits.
Since 0.13.0 an open `GET /v0/events` stream counts as a request in flight,
for at most 8 hours from when it opened: a live view left open keeps the host
up, but not for ever. Past the cap the stream stays open and the 30-second
idle window starts from the cap. `GET /v0/host` reports the open streams and
how much longer they hold the host (`event_streams`, below). A `GET` sent with
the header `X-Hekma-Passive: 1` is not counted as a request at all (since
0.13.0): `hekma top` marks its 2-second reads that way, so only its event
stream, inside the cap, holds the host. Any other method counts whatever it
carries.

## The operator listener (`--listen`)

```bash
CONTROL_BEARER="s3cret" hekma serve --listen 127.0.0.1:8477 --bearer-secret CONTROL_BEARER
```

- `--listen <addr>` — an additional address to serve the API on (a socket
  address like `127.0.0.1:8477`). Default: off — only the local endpoint
  exists.
- `--bearer-secret <name>` — the NAME of the operator's bearer secret.
- `--tls-cert <pem>` + `--tls-key <pem>` — serve `--listen` over **HTTPS**
  with this PEM certificate chain and private key. **Required for a
  non-loopback address.**

`--listen` and `--bearer-secret` are validated together: **both or neither** —
a half-configured API is a usage error before anything starts, and so is an
unparseable address. The secret NAME resolves at startup through the same
composite resolver every Hekma secret uses: the environment variable with
that exact name first, then a key in the state root's `secrets.toml` (which
must not be group/other readable). Two resolved shapes refuse the startup
with a typed error before anything binds or opens: an **unresolvable** name
(the API never serves unauthenticated) and a secret that resolved to an
**empty value** (an empty bearer could never authenticate — the error names
the reference to fix). When the listener is up, the host prints a
`control api listening on <addr> (v0, unstable — bearer required; http|https)`
notice on stderr; that notice is the address of record (with port `0`, it
carries the OS-chosen port).

**Beyond loopback, TLS is required.** A `--listen` address that is not
loopback (for example `0.0.0.0:8477`, the container recipe) without
`--tls-cert` and `--tls-key` is refused with exit code `2` before the host
takes its lock, binds or opens anything. The two TLS flags go together (one
alone is a usage error) and need `--listen`; the PEM files are read when the
host starts, and an unreadable file or a key that does not match the
certificate is refused the same way, naming the path. With both, the listener
answers HTTPS only — a plain-HTTP request on it fails the TLS handshake and is
never served. A loopback `--listen` may use TLS too; the local endpoint never
does. The TLS stack is the vendored rustls + ring pair the engine already
ships — no system TLS library. For the full container posture — the static
build, the stop-grace mapping, the volume-backed state — see
[Running Hekma as a container supervisor](hosting.md).

## Auth

Every route on every listener — `/v0/version` included — requires
`Authorization: Bearer <token>`. Credentials go through one **credential
resolver**: it holds the SHA-256 of each credential with its **class**, hashes
the presented value and compares it in constant time against every entry, then
checks the class against the authority matrix for the route's family. The
**operator/Host bearer** class carries two credentials: the local endpoint's
token (from `control.json`) and the `--bearer-secret` value. Both work on both
listeners. [Run Keys](#run-keys) and refresh credentials are issued by the
engine and resolved by their hash; a credential whose class a route does not
allow answers a typed `403 forbidden`. A binding's announce credential
(`hk_ann_`) is resolved the same way, by its hash, on the announce, heartbeat
and close routes (see [Announce and heartbeat](#announce-and-heartbeat)). Node
credentials arrive later.

A missing or wrong credential — including several `Authorization` fields, a
scheme other than `Bearer`, or an empty value — answers `401 unauthorized` with
a `WWW-Authenticate: Bearer` challenge and a static refusal body that never
echoes the presented token; a revoked one answers `401 credential-revoked`.
Unrecognised presentations are counted, never logged: the host writes at most
one diagnostic line a minute with the counts by class prefix, and no value.
An engine-issued credential is recognised from an in-memory index or one
read-only database lookup before anything is locked or written, so a flood of
made-up tokens costs reads only and never delays the engine's own writes. If
that lookup itself fails, the request answers `500` with code `store` and a
fixed message; the cause goes to the host's diagnostics, never to the client.
The same is true one layer in: a store failure under an authenticated Run
Key's or refresh credential's request answers the same fixed `store` 500 —
the store's text is the Operator's, and the operator bearer's own requests
keep the surfaced reason.
A credential in a path or query is refused before authentication (see
[Never in a URL](#never-in-a-url)). No handler runs for an unauthenticated request,
and no secret VALUE ever enters a response, a log line, or an SSE frame — the
API projects no secret reveal at all (a `secret:NAME` config value renders
masked, exactly as the CLI displays it).

## Routes

| Method | Path | Purpose | Success |
|--------|------|---------|---------|
| `GET` | `/v0/version` | Self-description: identity, `v0`/`unstable` marker, the engine schema versions this build projects, and (since 0.13.0) `features`, the [additions](#live-view-additions-since-0130) this host serves | 200 |
| `GET` | `/v0/fleet` | Every instance's Fleet row (the `list --json` document, verbatim) | 200 |
| `POST` | `/v0/instances` | Register from exactly one adapter source: `{"name","kind"}` or `{"name","manifest"}` (an ABSOLUTE `adapter.toml` directory path) — both or neither is a 400. Optional `"config": [{"key","value"}, …]`: the instance's first config entries, written as one step with it (one refused entry and nothing is registered). The read-back then carries `config_warnings`, the engine's warn-only steering warnings (often empty); without that field the host does not know `config` and wrote none of it | 201 + `Location: /v0/instances/{name}` + read-back |
| `GET` | `/v0/instances/{name}` | One instance's Fleet row (the `show --json` document) | 200 |
| `DELETE` | `/v0/instances/{name}?disposition=&force=` | Remove an instance. `disposition` is `retain` (default — the Agent Home stays on disk) or `delete`; `force=true` removes a running instance (without it a running one is a 409 — stop it first): the instance is first stopped through the bounded stop ladder with the default 30 s window, so the request can take that long. On Windows, where no graceful signal is sent yet, the whole window elapses before the forced kill. Any other value is a 400 | 204, empty |
| `GET` | `/v0/instances/{name}/status` | Runtime status: the registry row, effective restart policy, restart count, failure cause | 200 |
| `GET` | `/v0/instances/{name}/capabilities` | The effective Capability Declaration projected onto this OS | 200 |
| `GET` | `/v0/instances/{name}/config` | The effective config (the `config get --json` document; values masked) | 200 |
| `PUT` | `/v0/instances/{name}/config` | Set one key: `{"key","value"}` — acknowledged with the post-write read-back plus the engine's warn-only steering warnings | 200 |
| `POST` | `/v0/instances/{name}/config/revealed` | Record that the instance's custodied provider key is about to be revealed ([key custody](run-keys.md#key-custody-preview--not-yet-supported), a preview): one `secret_revealed` event naming the secret, committed before the answer. `hekma agent config get --reveal` calls it first and prints nothing if it fails. Answers `{"schema_version","secrets"}` with the secret names (empty, and no event, when the instance custodies nothing) | 200 |
| `GET` | `/v0/instances/{name}/events` | Cursor pull: the engine's resync batch for one instance (lossless + idempotent) | 200 |
| `POST` | `/v0/instances/{name}/start` | Start the agent. Optional body `{"detach": true}`: the handle is disarmed at spawn, so the agent also survives this host's crash or kill; a normal stop of this host still stops it (a stop that fails is reported as `NOT stopped` and can leave it running for the next host), unless it runs in its own Shim with Handoff Mode on, and an in-place upgrade stops it unless it runs in its own Shim (an `engine-observed` instance is refused). A PRESENT body must be a JSON object (a bare array such as `[true]` is a 400) and must parse. A start that key custody refuses is `409 custody-refused` (see the error kinds below). The read-back also carries additive `run_id` (the open Run id, when one is open) and `acp_session_id` (for an `acp` agent whose handshake established one) | 200 + read-back |
| `POST` | `/v0/instances/{name}/stop` | Stop through the bounded ladder; optional body `{"window_secs": N}` (1..=86400, out-of-bounds is a 400). A PRESENT body must be a JSON object (a bare array such as `[30]` is a 400) and must parse — only a truly ABSENT body means the engine's default window | 200 + read-back |
| `POST` | `/v0/instances/{name}/pause` | Pause the agent | 200 + read-back |
| `POST` | `/v0/instances/{name}/resume` | Resume a paused agent | 200 + read-back |
| `POST` | `/v0/instances/{name}/drain` | Drain the agent (pause command → bounded idle wait → stop); optional body `{"timeout_ms": N}` (`1..=600000`, out-of-bounds is a 400; a truly absent body means the manifest tier, else the engine default; a PRESENT body must be a JSON object — a bare array such as `[1500]` is a 400). BOTH outcomes are `200` — a timed-out drain still stopped the agent, and the document reports it honestly (`completed: false`, with `waited_ms` the measured wait) rather than as an error. Draining a non-running instance is refused with the lifecycle verbs' 409 conflict, and so is a declared pause command that fails (nonzero exit / spawn failure / overrun — the adapter refused the verb, the agent is untouched, so it is a retryable 409 `conflict` carrying the rendered command, never a 500). The response is `{"schema_version", "instance", "completed", "waited_ms"}` | 200 + read-back + outcome |
| `POST` | `/v0/instances/{name}/send` | Send `{"text": "…"}` to the running agent's input channel. The host holds the input pipe of every agent it started, so this reaches an agent another client started | 204, empty |
| `PUT` | `/v0/instances/{name}/memory` | Attach a Memory Backing: `{"kind": "filesystem"}` or `{"kind": "native"}` (terminal states only). The response is `{"schema_version","instance","dir","kind","guarantee","declared"}`; if the read-back fails after the attach committed, it is still a `200` with the three read-back fields `null` and `readback_error` naming the failure | 200 |
| `DELETE` | `/v0/instances/{name}/memory` | Detach the Memory Backing (metadata only — the managed directory stays on disk) | 204, empty |
| `PUT` | `/v0/instances/{name}/restart-policy` | Set the Restart Policy: `{"policy": "never"}` or `{"policy": "on-failure"}` — acknowledged with the runtime status read-back | 200 |
| `GET` | `/v0/events` | The live SSE stream (below) | 200, stays open |
| `GET` | `/v0/export` | The global outbox pull (below): ONE bounded batch of committed events in ONE global order, ack-cursor-resumable | 200 |
| `POST` | `/v0/export/ack` | Advance the durable export ack cursor: `{"seq": N}` — monotonic and idempotent, the cursor as persisted comes back | 200 |
| `POST` | `/v0/runs` | Open a child Run (below): exactly one of `parent_run_id` or `parent_instance`, plus optional `labels`, `token_budget`, `dollar_cap`, `breach_action`, `external_id` and `issue_credentials` (default `true`: the response carries the child's Run Key and refresh credential once) | 201 + `Location: /v0/runs/{id}` + the Run |
| `GET` | `/v0/runs` | The Run listing (below): `?selector=&view=exceptions\|all&limit=&cursor=` — the same document `hekma ps --json` prints. Since 0.13.0, `&include=verbs,rate,latched` adds per-Run keys to each item ([below](#include-on-the-run-reads)) | 200 |
| `GET` | `/v0/runs/{id}` | One Run: its row, labels, limits, subtree usage and open children. Since 0.13.0, `?include=verbs,rate,latched` adds the same keys beside `run` | 200 |
| `GET` | `/v0/runs/resolve?suffix=` | Since 0.13.0: the Runs whose id ends in the suffix ([below](#run-lookup-by-suffix)) | 200 |
| `POST` | `/v0/runs/{id}/close` | Close a child Run and every Run beneath it (idempotent; a Run that owns an agent's process is a 409 — stop the instance) | 200 + the Run |
| `POST` | `/v0/runs/refresh` | Trade a refresh credential (the bearer) once for a new Run Key and refresh credential (below) | 200 + the new pair |
| `POST` | `/v0/runs/announce` | Announce a Run beneath the bearer announce credential's binding: `{"external_id", "labels"?}` (below) | 201 + `Location` + the Run and its pair once, or 200 + the renewed Run |
| `POST` | `/v0/runs/{id}/heartbeat` | Renew a Run's Lease (below); `409 run-ended` on an ended Run | 204 |
| `POST` | `/v1/metrics` | Inbound OTLP/HTTP+JSON metrics under an announce credential (below) | 200, or 200 + `partialSuccess` |
| `POST` | `/v0/runs/{id}/revoke-keys` | Revoke a Run's keys, and by default every key issued under them: `{"cascade": bool}` (Operator only, below) | 200 |
| `GET` | `/v0/runs/{id}/keys` | A Run's credentials by token id, class, state and launch generation, never a value (Operator only, below) | 200 |
| `GET` | `/v0/runs/{id}/labels` | One Run's labels, bound and caller, each with its `source` and (bound) `origin` | 200 |
| `PATCH` | `/v0/runs/{id}/labels` | Bind and unbind labels as the Operator (below): `{"set": {…}, "remove": […], "dry_run": bool}` | 200 + the labels after |
| `POST` | `/v0/runs/{id}/stop` · `/pause` · `/resume` · `/drain` | A lifecycle verb on one Run (below): the agent's own verb on the Run that owns its process (`stop` takes `{"window_secs"}`, `drain` `{"timeout_ms"}`, as on the instance routes); on a Run with a wire path and no process, `pause` holds its calls, `resume` releases them, and `stop` and `drain` reject them and end the Run (cause `stopped` or `drained`) and every Run beneath it; any other Run is a 409 naming its depth or the ancestor that holds it; for a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key, the 409's message names `hekma hold`, `hekma release` or `hekma reject` (the CLI counterparts of `POST /v0/runs/{id}/hold`, `/release` and `/reject`), which act on those calls, instead, and `hekma run close` | 200 + `{"schema_version", "run_id", "instance"}` (drain adds `completed`, `waited_ms`; `agent`, the agent's name, replaces `instance` if it cannot be read back after the verb), or, for a Run with a wire path and no process, `{"schema_version", "run_id", "acts_on": "calls"}` with `agent` when it is inside one |
| `GET` | `/v0/runs/{id}/limits` | One Run's budget read: the limits set on it, the resolved limits with their sources, usage, headroom and latches | 200 |
| `PATCH` | `/v0/runs/{id}/limits` | Set or clear limits on one Run (below): `{"tokens_per_run"?, "tokens_cumulative"?, "dollars_per_run"?, "dollars_cumulative"?, "breach_action"?, "scent_check"?, "clear": […], "dry_run": bool}` (`scent_check` is the Run's own Caller's, to tighten its [Scent-Check Mode](run-keys.md#scent-check-modes); a lower value is `403 raise-forbidden`, and the Operator gets `400 invalid-request` naming the Policy surface; `scent_check` alone in the body is a complete change, and a mode cannot be cleared) | 200 + the outcome |
| `POST` | `/v0/runs/select` | Resolve a Selector into a set to act on: `{"selector": "team=core"}` (below) | 200 + `{"schema_version", "token", "runs", "matched", "expires_at"}` |
| `POST` | `/v0/runs/stop` · `/pause` · `/resume` · `/drain` · `/close` | Act on a selected set: `{"set_token": …}` (plus `window_secs` on `stop`, `timeout_ms` on `drain`) | 200 + one result per Run |
| `PATCH` | `/v0/runs/labels` | Bind and unbind labels on a selected set: `{"set_token", "set", "remove"}` | 200 + one result per Run |
| `POST` | `/v0/runs/limits` | Set or clear limits on a selected set: `{"set_token", …the limit fields}` | 200 + one result per Run |
| `GET` | `/v0/policies` | Every Policy, `default` included, ordered by name | 200 |
| `GET` | `/v0/policies/{name}` | One Policy: its Selector, limits and (on `default`) its model-keyed Rate table | 200 |
| `POST` | `/v0/policies` | Create a Policy: `{"name", "selector", "tokens_per_run"?, "tokens_cumulative"?, "dollars_per_run_micros"?, "dollars_cumulative_micros"?, "breach_action"?, "rate"?}` — answers the matched and fallback counts | 201 + `Location: /v0/policies/{name}` |
| `PATCH` | `/v0/policies/{name}` | Change a Policy: `{"selector"?, "set": {limits}, "clear": […], "rates": {"set": {model: rate}, "remove": [models]}, "dry_run": bool}` | 200 + the Policy after (or as planned) |
| `DELETE` | `/v0/policies/{name}` | Delete a Policy; its matched Runs re-resolve under what remains (`default` is refused) | 204 |
| `GET` | `/v0/bindings?after=&limit=` | Every endpoint binding, by name (`limit` default 100, at most 256; `after` is the previous page's last name; the answer carries `next_after`) | 200 |
| `POST` | `/v0/bindings` | Create a binding: `{"name", "prefix", "upstream", "labels"?: [["key","value"], …], "custodied_key"?: "secret:NAME"}` | 201 + `Location: /v0/bindings/{name}` + the binding |
| `GET` | `/v0/bindings/{name}` | One binding: its prefix, upstream, labels, custodied-key reference and routes | 200 |
| `PATCH` | `/v0/bindings/{name}` | Change a binding: `{"prefix"?, "upstream"?, "labels"?, "custodied_key"?}` (`labels` replaces the set; `"custodied_key": null` removes the reference) | 200 + the binding |
| `DELETE` | `/v0/bindings/{name}` | Delete a binding; its Run, its split Runs and the Runs announced beneath it end with cause `binding-removed`, and every Run beneath them as `parent-ended` | 204 |
| `PUT` | `/v0/bindings/{name}/routes/{route}` | Add or replace a reroute route: `{"name", "upstream", "custodied_key"?}` (the route a Run's calls take under `hekma reroute --via <binding>/<route>`) | 200 + the binding |
| `DELETE` | `/v0/bindings/{name}/routes/{route}` | Remove a reroute route | 200 + the binding |
| `POST` | `/v0/bindings/{name}/credentials` | Issue the binding's `{"class": "announce"\|"proxy-access"}` credential, revoking the previous one of that class. The token is in this answer only | 200 + `{"class", "token_id", "token", "note"}` |
| `POST` | `/v0/bindings/{name}/credentials/revoke` | Revoke the binding's active credential of `{"class"}` | 204 |
| `GET` | `/v0/bindings/{name}/credentials` | The binding's credentials: token ids, classes and states, never a value | 200 |
| `GET` | `/v0/proxy` | Where the metering proxy listens (`running`, `url`, `port`, `bind`, `tls`, and `public_url` when it binds beyond loopback and `--proxy-public-host` names the address clients use; `url` is the address a supervised agent uses, `http://127.0.0.1:<port>` or the loopback address the proxy is bound to), or why it is not running (`error`); and whether forwarded calls carry the identity headers (`identity_headers`, `stored_identity_headers`, `forced_by_flag`) | 200 |
| `PATCH` | `/v0/proxy` | Turn the outbound identity headers on or off: `{"identity_headers": false}`. Stored, and applied to the very next forwarded call unless this host was started with an identity-header flag (then from the next start without it); one `proxy_setting` event. Answers the `GET` document | 200 (`400` a body that is not JSON, `415` no JSON `Content-Type`, `422` a bad value) |
| `GET` | `/v0/host` | This Service Host: `schema_version`, `pid`, `hekma_version`, its Handoff Mode (`handoff`, and `handoff_chosen` when a flag or the environment set it), whether agents run in their own Shim (`shim`), whether the service manager keeps them running when the host stops (`handoff_check`: `verified`, `unsafe` or `unverified`, with `handoff_check_detail`), and `recovery`: the `recovery` event this start recorded after acting on what the previous host left, in the event's own shape (`kind: "recovery"` among its fields), or `null` when it found nothing to reconcile ([hosting](hosting.md)); since 0.13.0, `event_streams`: `{"open", "hold_cap_secs", "hold_remaining_secs"}`, how many `GET /v0/events` streams are open, the 8-hour hold cap, and how much longer the open streams keep an auto-started host from idling out (`null` when none holds it). Operator only | 200 |
| `POST` | `/v0/host/upgrade` | Hand this host over in place to a fresh copy of its binary (the one now installed): `{"schema_version": 1, "upgrading": true}` once the request is taken. The new host's pid replaces this one in `control.json` once it serves. Operator only; `409 upgrade-unsupported` on an OS without the hand-over (Windows today). `hekma serve --upgrade` calls it | 202 |
| `GET` | `/v0/calls?run=&token_id=&outcome=&disposition=&status_class=&model=&depth=&binding=&from=&to=&view=all\|problems&limit=&cursor=` | The metering proxy's per-call records, newest first (see [Per-call records](#per-call-records)) | 200 |
| `GET` | `/v0/calls/{call_id}` | One per-call record | 200 + `{"schema_version", "call"}` |
| `GET` | `/v0/calls/summary?by=model\|run\|binding\|day&from=&to=&run=&binding=` | Since 0.13.0: the per-call records summed by group, with their estimated cost ([below](#calls-summary)) | 200 |

The identity-bearing reads return the engine's own documents — the same wire
shapes (and schema versions) the CLI already renders. A `POST` lifecycle verb
answers with a fresh `GET`-style read-back of the instance, so a client never
has to guess what the verb actually did. Registration is committed-truth: the
`201` (with its `Location` header) answers as soon as the registration is
durable; the read-back body is the courtesy payload, and in the rare race
where the instance is removed again before the read-back runs, the `201` +
`Location` still stand with an empty body — the client resolves the truth at
the `Location`. A `PUT .../config` is serialized per host (write + read-back
under one lock), so a response's read-back always reflects the value ITS
request wrote; `GET`s stay unsynchronized snapshots.

## Endpoint bindings and the metering proxy

The `/v0/bindings` family and `/v0/proxy` are for the Operator bearer only; a Run Key, a refresh credential or an announce credential gets `403 forbidden` there, and a proxy-access credential, which the Control API does not accept at all, gets `401 unauthorized`. An endpoint binding routes a client Hekma did not start through the [metering proxy](metering-proxy.md): calls on its path prefix forward to its upstream and are charged to Runs carrying its labels. Each change is one `binding` event (`created`, `changed`, `deleted`, `route-added`, `route-removed`, `credential-issued` or `credential-revoked`), committed with its outbox row and published on `GET /v0/events`.

A refusal carries an `error.code`:

| Code | Status | When |
|---|---|---|
| `binding-invalid` | 400 | A field fails its rule; the message names the field |
| `binding-not-found` | 404 | No binding has the name |
| `binding-route-not-found` | 404 | The binding has no route with the name |
| `binding-exists` | 409 | A binding already has the name |
| `binding-prefix-taken` | 409 | Another binding has the prefix |
| `binding-limit` | 409 | 256 bindings, or 16 routes on one binding, already exist |
| `binding-legacy-route` | 409 | A `/` binding while an upgraded agent holds the legacy root route |

The binding credentials are issued and listed now. The announce credential is accepted on the [announce, heartbeat and close](#announce-and-heartbeat) routes; a proxy-access credential authenticates calls from other machines to a [metering proxy bound beyond loopback](metering-proxy.md#beyond-loopback), on its binding's prefix only. The answer's `note` says which.

**The identity-header switch.** `PATCH /v0/proxy` with `{"identity_headers": true|false}` stores the setting in the state directory and publishes it before it answers, so the very next forwarded call follows it, unless this host was started with an identity-header flag (the flag keeps winning, and the stored value applies from the next start without it); an auto-started host reads it at start. A body that is not JSON is `400`; a request without a JSON `Content-Type` is `415`; a value that is not a boolean, a missing value, or any other field is `422`. The answer, like `GET /v0/proxy`, carries:

- `identity_headers`: what this host run uses (a binding's own setting aside);
- `stored_identity_headers`: the stored setting;
- `forced_by_flag`: `true` when this run was started with `--identity-headers` or `--no-identity-headers`, which override the stored setting until the host stops.

Each change is one `proxy_setting` event (`setting: "identity-headers"`, `value: "on"|"off"`), committed with its outbox row and published on `GET /v0/events`. A binding's own setting is its `identity_headers` field (`true`, `false`, or `null` to follow the proxy setting) on `POST` and `PATCH /v0/bindings`, and a change carries the new value in the `binding` event's `identity_headers` (`on`, `off` or `inherit`). A binding that inherits the proxy setting leaves `identity_headers` out of its document. See [Hekma in front of a gateway](gateways.md#turning-the-identity-headers-off).

## Per-call records

`GET /v0/calls` and `GET /v0/calls/{call_id}` read the [metering proxy's](metering-proxy.md#reading-the-records) per-call records. They are for the Operator bearer only. A Run Key (a Run's own included), a refresh credential and a binding's announce credential get `403 forbidden`; a binding's proxy-access credential, which the Control API does not accept, gets `401 unauthorized`. Neither adds an event or an SSE frame.

The listing's query parameters are all optional: `run` (one Run's calls, never its child Runs'), `token_id`, `outcome`, `disposition`, `status_class`, `model`, `depth`, `binding`, `from` and `to` (an RFC 3339 window on the call's start, `from` inclusive and `to` exclusive; a `Z`, `z` or numeric offset such as `+01:00` is read as the same instant in UTC, and the echoed filter is that UTC instant, `2026-11-30T08:00:00.000000Z`, in the records' own shape. Percent-encode an offset's `+` as `%2B`, the safe form; a bare `+` ending a `from` or `to` value as `+HH:MM` is accepted too, though a query string decodes it to a space), `view` (`all` or `problems`), `limit` (default 50; `0` means the maximum of 1,000, and a larger value clamps to it) and `cursor`. The answer is `{"schema_version": 1, "filters", "skipped_segments", "items", "next_cursor", "scan_limited", "searched_back_to"}`, the same document `hekma calls list --json` prints. When a calls file was skipped, `skipped_files` is added: each skipped file's name and why it could not be read.

A refusal carries an `error.code`:

| Code | Status | When |
|---|---|---|
| `invalid-cursor` | 400 | The cursor is not one this listing printed (a Run listing's cursor included; the Run listing refuses a calls cursor the same way) |
| `invalid-limit` | 400 | `limit` is not a whole number |
| `invalid-run` | 400 | `run` is not a run id |
| `invalid-time` | 400 | `from` or `to` is not RFC 3339 with a `Z` or `±HH:MM` zone, is past `9999-12-31T23:59:59Z` once read in UTC, or `to` is not after `from` |
| `invalid-view` | 400 | `view` is neither `all` nor `problems` |
| `invalid-filter` | 400 | `outcome`, `disposition`, `status_class` or `depth` has a value this build does not know, or `token_id` is not 12 lowercase hex characters; the message names the parameter (and never repeats a `token_id` value) |
| `invalid-call-id` | 400 | The path's id is not a call id |
| `call-not-found` | 404 | No record has the call id |
| `calls-unavailable` | 503 | The calls store could not be read, or a lookup by id met a calls file it could not read (the record might be in it); retry |

## Live-view additions (since 0.13.0)

These additions serve live views such as a terminal dashboard. Every one is
additive on `/v0`, for the Operator bearer only (a Run Key, refresh or
announce credential gets `403 forbidden`), and `schema_version` stays `1`.
The documents that existed before are unchanged unless a request asks:
`GET /v0/runs` stays byte-identical to `hekma ps --json` without `include`.

**`features` on `GET /v0/version`.** The additions this host serves, so a
client can grey out what an older host lacks (a host without the field has
none of them):

| Feature | What it means |
|---|---|
| `include-verbs` | `?include=verbs` on the Run reads |
| `include-rate` | `?include=rate` on the Run reads |
| `include-latched` | `?include=latched` on the Run reads |
| `run-dry-run` | `{"dry_run": true}` on the per-Run verbs |
| `calls-summary` | `GET /v0/calls/summary` |
| `runs-resolve` | `GET /v0/runs/resolve` |
| `events-kinds` | `?kinds=` on `GET /v0/events` |
| `sse-holds-host` | An open event stream keeps an auto-started host alive (at most 8 hours) |

### `include` on the Run reads

`GET /v0/runs?include=verbs,rate,latched` (any subset, any order) adds keys
to each item; `GET /v0/runs/{id}?include=…` adds them beside `run`. An
unknown word is `400 invalid-include`.

- **`verbs`**: an object keyed by verb (`pause`, `hold`, `stop`, `resume`,
  `drain`, `release`, `reject`, `reroute`, `close`), each
  `{"available": bool, "code"?, "reason"?}`. A verb that is not available
  carries the `error.code` and the reason its act would answer now: the same
  planners answer both, so `available: false` with `code: "verb-unavailable"`
  means `POST /v0/runs/{id}/{verb}` answers that `409`. `close` on an ended
  Run is reported unavailable (`run-ended`), though the act itself answers
  `200` and changes nothing. `reroute` is planned as a reroute to a route;
  the route itself is checked only by the act.
- **`rate`**: the Run's burn rate over the trailing 60 seconds, from the
  usage ledger's timestamps (second precision), or `null` with fewer than 2
  usage records in the window. `{"window_secs": 60, "samples", "tokens",
  "tokens_per_sec_milli", "since_host_start": false, "projection"?}`:
  `tokens_per_sec_milli` is tokens per second × 1000, and the figures cover
  the Run's subtree. `projection`, when the Run has a token limit, is the
  tightest one: `{"dimension", "remaining_tokens", "secs_to_limit"}`
  (`dimension` is `tokens_per_run` or `tokens_cumulative`; `secs_to_limit` is
  rounded up, and `0` once the limit is reached). Dollar limits are not
  projected yet.
- **`latched_since`**: each latched breach with when it latched,
  `[{"dimension", "scope", "action", "since"}]` (`since` is RFC 3339 UTC).
  The listing's own `latched` entries are unchanged.

A Run that is compacted away between the listing and the decoration gets
`null` for `verbs` and `latched_since`.

### Dry runs on the per-Run verbs

`POST /v0/runs/{id}/{verb}` with `{"dry_run": true}` in its body (`pause`,
`resume`, `stop`, `drain`, `hold`, `release`, `reject`, `reroute`, `close`)
plans the verb and changes nothing:

```json
{
  "schema_version": 1,
  "dry_run": true,
  "run_id": "run_…",
  "verb": "hold",
  "would": "hold",
  "acts_on": "calls",
  "from": "active",
  "to": "held",
  "reasons": [],
  "affected_runs": ["run_…"]
}
```

`would` is the act the verb maps to on this Run: on a Run with a wire path
and no process, `pause` would `hold` its calls and `stop` would `reject`
them. `from` is the Run's status now and `to` the status the act leaves it
in; `reasons` adds what still stands after the act or how far it reaches.
`acts_on` is `process` (the verb reaches the agent's process, so every open
Run of that agent; `agent` names it), `calls` (the Run's model calls at the
metering proxy) or `run` (the Run's own row: `close`). `affected_runs` is the
Run and every open Run beneath it. A verb the Run cannot take answers the
act's own refusal (the `409` and code `include=verbs` names). A dry run is
for the Operator bearer only, on `close` too, where a Run Key may act. An
older host ignores `dry_run` and acts, so check `features` for `run-dry-run`
first.

### Run lookup by suffix

`GET /v0/runs/resolve?suffix=7K4M1N5P` answers the Runs whose id ends in the
suffix, newest first:

```json
{ "schema_version": 1, "suffix": "7K4M1N5P", "matches": ["run_…"], "unique": true, "truncated": false }
```

The suffix is 6 to 26 Crockford base32 characters, any case (`I`, `L`, `O`
and `U` are refused, never mapped). A Run id is `run_` plus a ULID whose
last 16 characters are random, so 6 characters (32⁶, about a billion
values) keep the chance that a given suffix names a second Run under 0.01%
with 100,000 Runs. No match is a `200` with an empty list; more than 20
matches lists 20 with `truncated: true`. A missing or malformed suffix is
`400 invalid-suffix`.

### Calls summary

`GET /v0/calls/summary?by=model|run|binding|day&from=&to=&run=&binding=`
sums the [per-call records](#per-call-records) by group (`by` defaults to
`model`; `day` is the call's start date in UTC). `from`, `to`, `run` and
`binding` filter as on `GET /v0/calls`, with the same refusals; without
`from` and `to` every kept record counts. A `by` outside the list is
`400 invalid-by`.

```json
{
  "schema_version": 1,
  "by": "model",
  "from": null,
  "to": null,
  "groups": [
    { "key": "gpt-5", "calls": 12, "problems": 1,
      "tokens": { "input": 9000, "output": 2100, "cached": 0 },
      "unknown_token_calls": 1,
      "cost": { "micros": 34800, "estimate_label": "estimated" },
      "unpriced_calls": 0 }
  ],
  "totals": { "calls": 12, "problems": 1, "…": "…" },
  "scan_limited": false
}
```

`problems` counts calls with a non-`pass` disposition, a non-`completed`
outcome or a status outside 2xx and 3xx (the `view=problems` rule). A group
without a key (a call with no model, Run or binding) has no `key`. Money is
in micro-dollars (`34800` is $0.0348) with its estimate label: the cost is
the sum of the usage-ledger rows charged to the group's calls at the rates
those rows stored, so a call the ledger has no priced row for counts in
`unpriced_calls` and not in `cost`; `cost` is `null` when no call in the
group is priced. `scan_limited` is `true` when more than 1,000,000 records
matched and the summary stopped there; `skipped_files` names a calls file
that could not be read, as on `GET /v0/calls`.

| Code | Status | When |
|---|---|---|
| `invalid-include` | 400 | `include` names a word other than `verbs`, `rate` or `latched` |
| `invalid-kinds` | 400 | `kinds` on `GET /v0/events` names an unknown kind, or none |
| `invalid-by` | 400 | `by` on `GET /v0/calls/summary` is not `model`, `run`, `binding` or `day` |
| `invalid-suffix` | 400 | `suffix` on `GET /v0/runs/resolve` is missing, shorter than 6 or longer than 26 characters, or not Crockford base32 |

## Runs

A Run is one unit of agent work with a stable run id (see
[Runs](runs.md)). Every started instance owns one; a Host opens **child
Runs** under it for its own units of work:

```text
POST /v0/runs
{
  "parent_instance": "my-agent",
  "labels": {"task": "review"},
  "token_budget": 20000,
  "dollar_cap": "1.50",
  "external_id": "job-42"
}
```

`parent_run_id` names any open Run instead of an instance. `labels` are caller
labels. `token_budget` and `dollar_cap` (a dollar string) are per-run ceilings
over the child and its own children; they take `breach_action` `warn` (the
default), `pause`, `stop` or `block`. `pause` holds the child's calls and `stop` refuses them, and `block` fences them, so all three are refused (`action-unavailable`) for a child Run whose calls do not pass through the metering proxy.
A retried request with the same `external_id` answers `201` with the same
Run. External ids are scoped by who opens: the operator bearer and Hosts
share one namespace, and each Run's keys have their own, so a Run Key can
neither take over nor discover an id the Operator or a Host uses. The response (and `GET /v0/runs/{id}`) is
`{"schema_version": 1, "run": {…}}`: the run id, `control_depth`,
`wire_path`, `status`, `anomalies`, `parent_run_id`, `instance`,
`process_owner`, `end_cause`, timestamps, `labels` (each with its `source`),
`limits`, `usage` (input, output and cached tokens plus `cost_micros`, over the
Run's subtree, labelled `estimated`), `open_children`, and, on a Run that
owns a supervised process, `custody`: `{"state": "on" | "off", "reason"}`
with `held` when on, or `no-held-key`, `opted-out` or `pre-custody` when off
([key custody](run-keys.md#key-custody-preview--not-yet-supported), a
preview). The listing's rows (`GET /v0/runs`) carry the same `custody` field.

A `200` from `GET /v0/runs/{id}` is always a `run` document. A Run compacted
past the [retention window](#retention) answers `410 Gone` with code
`run-compacted` and a message naming compaction, and the kept summary (the
document `hekma run show --json` prints) rides in the error body, beside
`error`, under `compacted_run`:
`{"schema_version": 1, "error": {"kind": "not_found", "code": "run-compacted", "message": "…"}, "compacted_run": {"run_id", "input_tokens", "output_tokens", "cached_tokens", "cost_micros", "pricing_known", "labels", "end_cause", "control_depth", "created_at", "ended_at", "compacted_at"}}`.
The totals include the Run's descendants. `cost_micros` is `null` when the Run
was unpriced (no cost and no Rate). This differs from the live `run` document,
whose `usage.cost_micros` is `0` for an unpriced Run; read its `policy.rate` there
to tell an unpriced Run from a free one. `pricing_known` is `false` when the
summary cannot tell: it was compacted before schema 31 with no cost, or the
Run's Policy resolution could not be read when it was compacted. Its zero may be
an unpriced Run. An id never stored is
`404 run-not-found`, and a store failure reading the summary is the usual
store error (`500`, code `store`), never a `404`. Besides this read, only
[reconciliation](#reconciliation) answers a compacted Run (its stored
submissions stay readable and replay; a new one is `409 run-compacted`):
every other route on its id (labels, limits, the verbs) is
`404 run-not-found`.

Run refusals carry a stable `error.code` beside the `kind`:

| `code` | Status | When |
|--------|--------|------|
| `run-not-found` | 404 | No Run has the id |
| `run-compacted` | 410 | `GET /v0/runs/{id}` on a Run compacted past the retention window; the summary is in the body under `compacted_run` |
| `no-open-run` | 409 | `parent_instance` has no open Run (start it first) |
| `parent-ended` | 409 | The parent Run has ended |
| `owns-process` | 409 | `close` on a Run that owns an agent's process |
| `nesting-too-deep` | 400 | The child would nest more than 8 levels deep |
| `action-unavailable` | 400 | The Breach Action cannot execute at the child's depth; the message names the depth and the Metering Source |
| `invalid-request` | 400 | A malformed label or field |
| `run-ended` | 409 | The Run has ended, so it cannot change |
| `run-compacted` | 409 | A reconciliation with a new reference on a compacted Run; a retry of a stored submission still replays, and `GET` still lists them |
| `reconciliation-conflict` | 409 | A reconciliation reuses a reference the Run holds with different figures |
| `verb-unavailable` | 409 | A lifecycle verb the Run's depth does not serve: an `observed` Run, or a Run whose calls skip the metering proxy (for `hold`, `reject` and `reroute` to a route: one that, with every Run beneath it, reaches it by no wire path, no Lease and no active Run Key, where the Lease an `observed` Run holds does not count, being only a heartbeat; a Run with no process acts on its calls otherwise); a lifecycle verb's message names the depth, or, for a `held` child, the Run above it that holds it, or, for a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key, `hekma hold`, `release` or `reject` (the CLI counterparts of the hold, release and reject routes), which act on those calls, and a refused `hold`, `reject` or `reroute` says why none of its calls can reach the proxy; a `resume` of a `held` Run that nothing above holds is told to `hekma release` it, and one a Run above really holds names that Run |
| `scope-unavailable` | 400 | A cumulative ceiling on a child Run (the cumulative scope is the agent's lifetime usage) |
| `raise-forbidden` | 403 | A Caller loosening a limit (a Caller may only tighten) |
| `too-many-runs` | 400 | A Selector matches more than 1000 Runs |
| `set-token-not-found` | 404 | No pending set has the token (never issued, evicted, or issued before the host restarted — select again) |
| `set-token-expired` | 409 | The set's 10 minutes have run out |
| `set-token-used` | 409 | The set was already acted on (one act consumes it) |
| `set-token-foreign` | 403 | The token was issued to another credential |
| `label-from-config` | 409 | `remove` names a label the agent's `labels.<key>` configuration binds; the message names the key and how to change it |
| `label-not-bound` | 409 | `remove` names a label the Run set about itself (a caller label) |
| `label-bound` | 409 | A caller label names a key already bound on the Run |
| `instance-not-found` | 404 | No agent has the name given as a label target |
| `run-out-of-scope` | 403 | A Run Key acting on a Run outside its own Run's subtree |
| `forbidden` | 403 | A credential class the route's family does not allow |
| `unauthorized` | 401 | An unknown credential |
| `credential-revoked` | 401 | A revoked credential, a used refresh credential, or a key revoked while its request waited |
| `too-many-children` | 409 | A Run Key opening a 1001st open child under one parent |
| `credential-unavailable` | 503 | The operating system's random source failed, so no credential was issued and nothing changed |
| `credential-in-url` | 400 | A credential in the path or query (it is revoked) |

### Run Keys

A **Run Key** (`hk_run_…`) is a Run's own credential (see
[Run Keys](run-keys.md)). Every supervised launch gets one in
`HEKMA_RUN_KEY`; `POST /v0/runs` returns one for the child it opens, with a
refresh credential (`hk_ref_…`), unless the body sets
`"issue_credentials": false`:

```json
{
  "schema_version": 1,
  "run": { "run_id": "run_…", "…": "…" },
  "credentials": {
    "run_key": "hk_run_…",
    "refresh_credential": "hk_ref_…",
    "token_id": "3f9a1c0b7d2e",
    "refresh_token_id": "a81b44c90f13"
  }
}
```

The `credentials` object appears in that `201` only (and the refresh `200`,
both with `Cache-Control: no-store`); no other route, event, SSE frame or
export row ever carries a value. A retried `external_id` returns the existing
Run with no `credentials`.

**The authority matrix.** Every route belongs to one family, and every
credential class is allowed on some families only:

| Class | Operator routes | `POST /v0/runs` | `POST /v0/runs/{id}/close` | `PATCH /v0/runs/{id}/limits` | `POST /v0/runs/refresh` | `POST /v0/runs/announce` | `POST /v0/runs/{id}/heartbeat` | `POST /v1/metrics` |
|---|---|---|---|---|---|---|---|---|
| Operator/Host bearer | yes | yes | yes | yes | `403 forbidden` | `403 forbidden` | `403 forbidden` | `403 forbidden` |
| Run Key | `403 forbidden` | within its subtree | within its subtree | tighten only, within its subtree | `403 forbidden` | `403 forbidden` | within its subtree | `403 forbidden` |
| Refresh credential | `403 forbidden` | `403 forbidden` | `403 forbidden` | `403 forbidden` | yes | `403 forbidden` | `403 forbidden` | `403 forbidden` |
| Announce credential | `403 forbidden` | `403 forbidden` | the Runs it created | `403 forbidden` | `403 forbidden` | beneath its binding | the Runs it created | yes |

A binding's proxy-access credential (`hk_pxy_`) is in no row: no Control API route accepts it, so every one answers `401 unauthorized`, revoked or not. The same `401` answers a revoked announce credential, Run Key or refresh credential (`credential-revoked`), a Run Key whose Run ended, and a refresh credential that was already traded in, on every route but the refresh route, where a traded-in one is reuse. A supervised Run's key presented beyond loopback is `401 unauthorized` whatever the route's family allows.

"Operator routes" is everything else: the fleet, instances, configuration,
labels, Policies, the listing, `GET /v0/runs/{id}`, events, export, the
lifecycle and Selector-set routes, `revoke-keys` and `keys`. A Run Key acts
as its Run's **Caller**: it may open a child under its own Run or a
descendant (the child's labels are caller labels, and its own pair comes back
once), close a descendant, and tighten limits on its subtree — never raise
one (`403 raise-forbidden`). Any other Run is `403 run-out-of-scope`. A Run
Key cannot open another child once its parent has 1000 open children, or once
the root Run's whole tree holds 1000 open Runs beneath it, counting those the
operator bearer opened (`409 too-many-children`); the operator bearer itself is not
capped. A supervised agent's
key, and its refresh credential, are refused (`401 unauthorized`) on a
`--listen` listener that is not loopback; a listener bound to `0.0.0.0`
counts as beyond loopback, whatever address a request arrives from. Every Run Key request re-checks the key inside its own write, so a
request that arrives just after a revocation is refused and changes nothing,
whatever it names: a child open whose parent does not resolve, or that
retries an `external_id`, is refused too.

```text
POST /v0/runs/refresh                    Authorization: Bearer hk_ref_…
POST /v0/runs/{id}/revoke-keys           {"cascade": true}   (operator bearer)
GET  /v0/runs/{id}/keys                                      (operator bearer)
```

`POST /v0/runs/refresh` trades the presented refresh credential for a new
pair once (`{"schema_version":1,"run_id":…,"credentials":{…}}`); the old Run
Key is refused from the next request on. A used refresh credential presented
again revokes the current pair of its own launch (for a Run opened over the
Control API, the Run's current pair) and every used refresh credential of the
Run, raises the `credential-reuse` Anomaly and answers `401
credential-revoked`. A later launch's key is never revoked by an earlier
launch's credential. A used refresh credential also leaves service wherever
the credentials it belonged to do: at its launch's exit, at its Run's end,
and under a `revoke-keys` cascade. Seen in a URL it is reuse evidence — only
a holder of the value can put it there — and takes the same response as
presenting it (see [Never in a URL](#never-in-a-url)). `revoke-keys` revokes the Run's active credentials and its
used refresh credentials, so none of them can trigger a reuse later, and, unless `"cascade": false`, every credential issued under any
credential the Run held; it answers `{"schema_version":1,"run_id":…,
"cascade":true,"revoked":[{"run_id":…,"class":"run-key","token_id":…,
"cascaded":false},…],"reuse_cleared":false}` once the revocation is committed,
and clears `credential-reuse`. `keys` lists a Run's credentials — token id,
class (`run-key`, `refresh`, `announce`), state (`active`, `retired`,
`revoked`), launch generation, `issued_by` (a token id), times and the
revocation cause — never a value or a hash.

### Announce and heartbeat

A client Hekma did not start [announces](announce.md) itself under its
binding's announce credential (`hekma binding credential issue <binding>
--class announce`):

```text
POST /v0/runs/announce         Bearer hk_ann_…
  {"external_id": "job-7", "labels": {"step": "plan"}}
POST /v0/runs/{id}/heartbeat   Bearer hk_run_…, or the creating hk_ann_…
POST /v0/runs/{id}/close       Bearer hk_run_…, or the creating hk_ann_…
```

The announce claims `external_id` in the credential's binding namespace, the
one an `x-hekma-run` split uses, so a split Run announced later stays one Run.
A new identity, or one whose Run has ended, answers `201` with the Run at depth
`observed` (it has made no call yet), its `lease_expires_at` set, and its
custody-eligible pair once, with `Cache-Control: no-store`:

```json
{
  "schema_version": 1,
  "run": {
    "run_id": "run_…",
    "control_depth": "observed",
    "lease_expires_at": "2026-11-13T12:01:00Z",
    "…": "…"
  },
  "created": true,
  "credentials": {
    "run_key": "hk_run_…",
    "refresh_credential": "hk_ref_…",
    "token_id": "3f9a1c0b7d2e",
    "refresh_token_id": "a81b44c90f13"
  },
  "note": "This Run Key is shown once and is not stored. Keep it somewhere safe."
}
```

An identity whose Run is open answers `200` with `"created": false`, the
renewed Run and no `credentials`: its Lease is renewed and its Caller labels
replaced, and no new Run Key is issued, so a revoked key stays revoked. The
external id is 1 to 128 visible ASCII characters and at most 16 labels ride
it (`400 invalid-request`); a Caller label on a key the binding sets is `409
label-bound`; a full binding (1000 open announced or split Runs) or subtree
is `409 too-many-children`. A revoked announce credential is `401
credential-revoked`.

A heartbeat renews the Lease the Run holds, granting one to a wire Run that
held none (a child opened with `POST /v0/runs` is granted none: its heartbeat
is recorded as activity only), and brings a `silent` Run back to `active`. It
answers `204`; a Run outside the Run Key's subtree, or one the announce
credential did not create, is `403 run-out-of-scope`, and an ended Run is `409
run-ended`, naming the announce path, unless the request carries the ended
Run's own Run Key: ending a Run revokes its keys first, so that heartbeat is
`401 credential-revoked`. The operator bearer is refused on announce and
heartbeat (`403 forbidden`). The announce credential closes only the Runs it
created (`403 run-out-of-scope` otherwise); the Run ends with cause `closed`,
every Run beneath it with `parent-ended`, and their keys are revoked.

### Inbound telemetry

`POST /v1/metrics` takes an OTLP/HTTP+JSON metrics export request under a
binding's announce credential, the only class allowed there. An active
operator bearer, Run Key or refresh credential is `403 forbidden`; no
credential, a value never issued, a binding's proxy-access credential
(revoked or not: no Control API route accepts it), a revoked announce
credential, a Run Key or refresh credential, a refresh credential already
traded in, and a supervised Run's key presented beyond loopback are `401`.
It reads `hekma.run.external_id`, `hekma.label.*` and cumulative
`gen_ai.client.token_usage` sums or histograms (a histogram's `sum`; delta
series are skipped), claims the identity beneath the
credential's binding as an `observed` Run (never issuing a Run Key), and
records the increase in each count as `telemetry-reported` usage. It
answers `200`, with OTLP's `partialSuccess` (`rejectedDataPoints` and a
fixed message) when points were skipped; `400` for a body that is not an
OTLP JSON request, `409 too-many-children` past the binding's cap, `413`
over 4 MiB, `415` when the `Content-Type` header is not `application/json`, whatever the body holds (send protobuf or gRPC through a Collector), and
`503` with `x-should-retry: true` past the store's one-second bound. The
[telemetry docs](telemetry.md#inbound-telemetry-v1metrics) have the full
contract and a Collector recipe.

### Never in a URL

A request whose path or query carries an `hk_run_`, `hk_ref_`, `hk_ann_` or
`hk_pxy_` token, raw or percent-encoded, answers `400 credential-in-url` with a static
body before it is authenticated, and a complete active Run Key or refresh
credential so exposed is revoked (cause `exposed-in-url`). A binding's announce
or proxy-access credential so exposed is refused the same way but is not
revoked: revoke it with `hekma binding credential revoke`. A used refresh credential so exposed is
reuse evidence — only a holder of the value can put it there — so it takes
the same response as presenting it on the refresh route: the current pair of
its own launch is revoked, every used refresh credential of the Run is
revoked, a `reuse-detected` credential event is written and the
`credential-reuse` Anomaly is raised while the Run is open; one unauthenticated
request cannot quietly disarm the detection. A token-shaped value that was
never issued, or is already revoked, is refused and changes nothing. The scan
keeps at most 16 distinct tokens per URL; a request carrying more is refused
all the same, and the host writes a rate-limited diagnostic saying how many
it could not revoke. The [metering proxy](metering-proxy.md) refuses a
credential in a URL too, with a typed `400 hekma_credential_in_url`, and
forwards nothing, but it does not revoke the credential: anyone on loopback
could have sent that request, and revoking would let any local process cancel
any Run's key.

### The Run listing

`GET /v0/runs` is `hekma ps`'s read — every filter, Selector and page
parameter of the CLI has its equivalent here. Query parameters:

| Parameter | Meaning |
|---|---|
| `view` | `exceptions` (the default) or `all` |
| `selector` | `key=value[,key=value…]` — bound and caller labels alike |
| `limit` | Page size, default 50, at most 1000; `0` means the maximum, above the cap it clamps |
| `cursor` | The opaque cursor a previous page's `next_cursor` printed |

The answer is `{"schema_version": 1, "view", "selector", "items",
"next_cursor", "counts"}` — `items` byte-shape-equal to the CLI's `--json`
items. Each item flattens the Run's row (`run_id`, `control_depth`,
`wire_path`, `status`, `anomalies`, `instance`, timestamps, …) and adds
`labels` (each with `source` and bound `origin`), the subtree `usage`, the
instance `cumulative_usage` on process-owning rows only (absent on child
rows — a shared pot is not a per-Run figure), `latched` breaches as
`[{dimension, scope, action}]`, a `budget` headroom block against the
Run's **resolved** limits (the `BudgetView` field names plus the per-limit
`sources` and the `effective_action` after the depth fallback; dollar
figures only where a Rate prices them — an unpriced cap shows the
`unpriced-model` Anomaly instead), and `kept_on_pause` where the
breach-default upgrade holds the agent on `pause`. `counts` carries
`listed` (what the active view matches) and `healthy_open`. `next_cursor`
is `null` exactly when the read is exhausted — a final page that is exactly
full carries none. The cursor names only the last Run read, so send the next
page's request with the same `view`, `selector` and `limit`.

Malformed parameters are typed `400`s with their own `error.code`:
`invalid-selector`, `invalid-cursor` (a cursor this listing never minted —
including one from a future format), `invalid-limit` and `invalid-view`.

### Bound labels

`PATCH /v0/runs/{id}/labels` binds and unbinds labels on one Run with the
Operator's bearer — the same verb as `hekma label` (see
[Runs](runs.md#bound-labels)):

```text
PATCH /v0/runs/run_01JZ6Q9G3S8V2X7K4M1N5P0R2T/labels
{"set": {"team": "core"}, "remove": ["tier"], "dry_run": false}
```

A label in `set` is bound with origin `label-verb`; it outranks the agent's
`labels.<key>` configuration and any caller label on the same key. A key in
`remove` takes back a label set this way, and if the agent's configuration
binds the same key, its value returns (origin `config`) in the same change. An
absent key is unchanged. The request is all or nothing; `dry_run` answers with
the labels the change would leave and writes nothing. The answer is
`{"schema_version": 1, "run_id", "labels", "prior_labels", "changed",
"dry_run"}`: the Run's labels after (or as planned) and before, bound and
caller. An empty change, a malformed key or value, or a key both set and
removed is a `400 invalid_body`. Unlike the other bodies, an unknown field is
refused (`422 invalid_body`), so a misspelled `dry_run` never becomes a real
write. A change commits one `labels-changed` Run
event; repeating it changes nothing and emits nothing.
`GET /v0/runs/{id}/labels` answers `{"schema_version": 1, "run_id", "labels"}`.

### Reconciliation

`POST /v0/runs/{id}/reconciliation` submits a Run's confirmed usage, the
totals for the Run and its descendants; `GET` lists every submission, newest
first, for a compacted Run too. Operator bearer only (a Run Key is `403`).

```json
{"reference": "inv-2026-11", "source": "provider", "input_tokens": 120000,
 "output_tokens": 18000, "cached_tokens": 40000, "cost_micros": 2410000,
 "note": "November invoice"}
```

- **The body.** `source` is `provider` or `host` (default `host`). `cached_tokens`, `cost_micros` and `note` are optional, and unknown fields are refused.
- **The answer.** `{"schema_version": 1, "reconciliation": {…, "submitted_by", "submitted_at", "estimate": "reconciled"}, "replayed": false}`. A retry with the same reference and figures answers `replayed: true` and stores nothing. `submitted_by` is `operator` for every submission through the API: there is one Operator credential and no separate Host credential, so a Host's submission is recorded as the Operator's.
- **Refusals:**
  - `409` code `reconciliation-conflict`: the same reference with different figures;
  - `404` code `run-not-found`: no Run has the id;
  - `409` code `run-compacted`: the Run was compacted, so a new reference is refused (a retry of a stored submission still replays, and `GET` still lists them);
  - `400` code `invalid-request`: a bad source, reference or note;
  - `422`: a wrong shape.
- **The Run document.** `GET /v0/runs/{id}` carries `reconciled: {current, submissions, drift}` beside `usage` (labelled `estimated`), where `drift` is reconciled − estimated per dimension. `cached_tokens` appears only when both figures know them; `cost_micros` appears whenever the newest submission carries a cost.
- **Events and budgets.** Each accepted submission is one `reconciled` Run event. Budgets act on estimated figures only.

### Sweep settings

`GET /v0/sweep` reads the Lease sweeper's settings in force; `PATCH /v0/sweep`
changes any of them. Operator bearer only. See
[announce](announce.md#sweep-settings).

```json
{
  "schema_version": 1,
  "wire_inactivity_secs": 900,
  "silent_window_secs": 3600,
  "sweep_scope": "wire",
  "sweep_interval_secs": 5,
  "updated_at": "2026-12-01T09:00:00Z"
}
```

The `PATCH` body names `wire_inactivity_secs`, `silent_window_secs`,
`sweep_scope` (`wire` or `wire-and-children`) or any of them, and answers the
document above; unknown fields are refused. A window of 0, below the sweep
interval or past 2,592,000 seconds (30 days), an unknown scope, or a body
that names nothing is `400` with code `invalid-sweep`; a wrong type is `422`.
The settings are stored and the sweeper reads them at its next tick, within
`sweep_interval_secs`. `updated_at` is absent until a setting is first
changed. A Run the sweep marks `silent` (event cause `lease-expired` for a
lapsed Lease, `idle` for a Run that holds none) carries the `going-silent`
Anomaly,
and its `status-changed` event and Run documents carry `silent_ends_at`, the
time it ends if nothing renews it. A Run with work beneath it is
[not swept](announce.md#kept-runs): one that was `silent` returns to `active`
(cause `kept-by-child`) at a following sweep tick, unless its own calls are
parked, and its documents carry no `silent_ends_at`.

### Retention

`GET /v0/retention` reads the two retention windows and what compaction has
done; `PUT /v0/retention` changes either window. Operator bearer only.

```json
{
  "schema_version": 1,
  "settings": {"run_retention_days": 7, "calls_retention_days": 7, "updated_at": "2026-11-14T09:00:00Z"},
  "compaction": {"last_pass_at": "2026-11-14T09:00:01Z", "runs_compacted": 12, "segments_dropped": 1}
}
```

The `PUT` body names `run_retention_days`, `calls_retention_days` or both
(unknown fields are refused). A window outside 1 to 3650 days, or a body
that names neither, is `400` with code `invalid-retention`. A body the JSON
extractor refuses (a negative or non-integer window, a wrong type, an
unknown field) keeps the extractor's status, `422` (`400` for malformed
JSON, `415` for a missing content type, `413` for an oversized body), and carries the same code
`invalid-retention` with `kind` `invalid_body`, so one code names every
refused change. `updated_at` is absent until a window is first set, and
`last_pass_at` until a pass first finishes (a pass cut short still adds the
Runs it compacted to `runs_compacted`). The Run window is the listing's
ended-Run window and the compaction cutoff (see [Runs](runs.md#retention)).
A changed Run window moves the listing at once; compaction and the deletion
of calls files act on a changed window at the next pass, which runs when the
host starts and then about once a day while the host is awake (the timer does
not count time the machine sleeps), so a Run past a narrowed window stays whole
until then.

### Lifecycle verbs on a Run

`POST /v0/runs/{id}/stop`, `/pause`, `/resume` and `/drain` act on the Run
that owns an agent's supervised process exactly as the instance routes do —
same ladder, same bounds, same refusals — and answer with the run id and the
instance's read-back (if the verb committed but the agent cannot be read
back, the answer carries its name as `agent` instead). On a Run that owns no process and has a wire path,
they act on its model calls at the metering proxy: `pause` holds them,
`resume` releases them, `stop` and `drain` reject them and end the Run (end
cause `stopped` or `drained`; `POST /v0/runs/{id}/close` keeps `closed`) and
every Run beneath it, `parent-ended` (on the set forms, a member that the act
on a Run above it ended first is answered `stopped` or `drained`);
the answer carries no `instance` but `"acts_on": "calls"`, and, for a Run
inside an agent, that agent's name as `agent`. Each set result says the
same, a member ended from above included. Any other depth is a `409 verb-unavailable`
naming it. A child of either kind that is `held` only because an ancestor is
held or paused (`parent-paused`) has no hold of its own: `resume` (and
`release`) on it is a `409 verb-unavailable` naming that ancestor and the verb
asked, never a success. A set (`POST /v0/runs/resume` or `/release`) that
also lifts every Run above the child that holds it lifts the child too: the
child acts after the other members, is planned again at its turn and answers
like them (`resumed`, `released`; a Run with no wire path has nothing of its
own to resume, so it answers `resumed` once nothing holds it). A child with a
holder that is not a member, or whose holder's act did not free it (a
`release` does not resume a paused agent, a `resume` does not delete the hold
on an agent's Run), keeps the refusal. Releasing a child's own hold while a Run above it is
still held or paused clears that hold and leaves the child `held`. A wire
child still `held` after nothing above holds it any more is released for
real (a release of the Run above now frees it too).
An ended Run is a `409 run-ended`.

### Hold, release, reroute and reject

Operator or Host bearer only (a Run Key or announce credential is `403
forbidden`):

```text
POST /v0/runs/{id}/hold        hold the Run's calls at the metering proxy
POST /v0/runs/{id}/release     release them
POST /v0/runs/{id}/reject      refuse them (until the Run ends)
POST /v0/runs/{id}/reroute     {"route": "<binding>/<route>"}, or {"route": null}
POST /v0/runs/hold|release|reject|reroute   {"set_token": …, "route"?: …}
```

A set answers the results document, each row's `outcome` `held`, `released`,
`rejected` or `rerouted` (`unchanged` where nothing changed, `refused` with
the reason). One Run's route answers `{"schema_version":1,"run_id":…,"changed":…,"reasons":[…],
"note":…}`: whether the verb changed anything, and the reasons standing
afterwards (`hold`, `reject`, `reroute <binding>/<route>`). A `release` that
leaves the Run's calls parked (its agent is paused, a budget `pause` holds
them, or a Run above it is held) adds `still_parked`, a sentence saying why
and what lifts it; so does a `resume` of a Run's calls or of an agent (see below), and each set
result. A set result's `still_parked` is written once the whole set has
acted, so a Run that another member of the same set released or resumed is
not told it stays parked for what that member lifted.
`POST /v0/instances/{name}/resume`, `POST /v0/runs/{id}/resume` and
`POST /v0/runs/resume` add the same field when the resume goes through for an
agent whose budget `pause` still parks its calls: where it could not pause the
agent they stay parked until the ceiling changes, and a `pause` still pending
is lifted by that or by pausing the agent and resuming it. They add it too when
an Operator `hold` stands on the agent's own Run, since a resume never lifts a
hold: the sentence says the hold still parks the agent's calls through the
metering proxy, names the Run, and gives `hekma release <run-id>`, which lifts
it. Where only the agent's own Run Key reaches the proxy it says the calls the
agent makes with that key stay parked; where the agent reaches it by a metered
route, that its calls do. It sits beside the budget sentence when both stand,
and is absent when a reject or a breach latched under `block` refuses
the calls instead. A resume of an agent that is still `running` does not go
through: it is a `409 conflict`, and when a budget `pause` or an Operator
`hold` still parks its calls the `error` object adds `still_parked` (the same kind of sentence) and
ends its `message` with it ([Errors](#errors)). Each verb sets
or clears only its own reason. An unknown route, or a route that would take
a held provider key off its origin, is `400 invalid-request`; `hold`, `reject`
and `reroute` to a route are `409 verb-unavailable`, naming why, for a Run that,
with every Run beneath it, reaches the metering proxy by no wire path, no Lease
and no active Run Key, where the Lease an `observed` Run holds does not count,
being only a heartbeat (such as an `observed` Run known only from its
telemetry, a Run opened without a Run Key, or one whose Run Key was revoked); `release` and
`reroute` with `{"route": null}` only clear what is stored, so an open Run is
never refused for want of a way to the proxy. A Run that reaches the proxy through its Run Key alone
(a self-reported agent's Run, or a Run opened inside it) is acted on, and the
answer then carries `qualifier`, a sentence saying that only the calls made
through the proxy with its Run Key are affected (or, for a release or a
reroute off where nothing reaches the proxy now, that nothing does; for a Run whose own Run Key was revoked, each hold or pause that still parks calls made later with a new Run Key, with what lifts it, or that no Operator hold or agent pause does). A `reroute` off on any Run, a wire-path Run included, also carries `qualifier` when a Run above is still set to send its calls to a route: it names that Run and the command that clears it (a hold or reject above can still win over that route). A set `release` or `reroute` off words each Run's `qualifier` once every Run of the set has acted. An ended Run is `409 run-ended`. The set forms answer one result per Run,
like every set act. See [the metering proxy](metering-proxy.md#hold-release-reroute-and-reject)
for what each reason does to a call.

### Limits on a Run

`PATCH /v0/runs/{id}/limits` sets limits on the Run itself (the same job as
`hekma budget set`, see [Runs](runs.md#run-limits)); `GET` reads them back.

```text
PATCH /v0/runs/run_01JZ6Q9G3S8V2X7K4M1N5P0R2T/limits
{"tokens_per_run": 500000, "dollars_per_run": "3.00", "breach_action": "pause"}
```

A limit set here outranks the agent's configuration and every Policy for
that limit and belongs to the Run: it ends with the Run, and the agent's
next start opens a new Run without it — the answer always carries
`"run_scoped": true`. `clear` takes `tokens-per-run`, `tokens-cumulative`,
`dollars-per-run`, `dollars-cumulative` and `breach-action`. The answer is
the outcome: `direction` (`raised`, `lowered`, `cleared`, `set`,
`unchanged`), `prior_limits` and `limits` (the Run's own), `resolution` (the
resolved limits, each with its source), and what the change `fired`,
`re_armed` and lifted from the fence (`fence_cleared`). A ceiling raised
above the usage re-arms its latch and lifts the matching `block` fence
reason on the live Run; one lowered to or below the usage breaches at once
and applies the Breach Action before the answer. `dry_run` plans and writes
nothing. An unknown field is refused (`422`), so a typo on a money field is
never silently dropped. This bearer is the Operator's; a Caller — a later
credential class — may only tighten (`403 raise-forbidden`), and its limits
are kept apart from the Operator's: each applies only while it is tighter
than the limit the Operator, the Host or a Policy sets, so a later
tightening below it wins again (the resolution then names the source
`caller` where the Caller's limit is the one that applies, and the read
carries them as `caller_limits`).

### Selector sets

To act on a set, select it once, then act on exactly that set:

```text
POST /v0/runs/select
{"selector": "team=core"}

→ {"schema_version": 1, "token": "hkset_…", "runs": [{…}, {…}],
   "matched": 2, "expires_at": "2026-11-12T10:20:00Z"}

POST /v0/runs/stop
{"set_token": "hkset_…", "window_secs": 30}

→ {"schema_version": 1, "verb": "stop", "dry_run": false, "matched": 2,
   "results": [{"run_id": "…", "outcome": "stopped", "instance": {…}},
               {"run_id": "…", "outcome": "refused", "error": {"kind", "code", "message"}}]}
```

The selection matches every non-ended Run carrying all the Selector's terms,
bound or caller, at most 1000 (`400 too-many-runs` beyond — never cut). Each
entry in `runs` is the Run's listing row, the same item `GET /v0/runs` serves
(the Run's fields plus its labels, usage, latches and headroom).
Listing Runs is a different, paged read; a set to act on never pages. The
token rides the request BODY, never a URL (URLs land in logs). It is 256
random bits, stored by the host only as a hash, bound to the credential that
selected it (another credential's use is `403 set-token-foreign`),
single-use (`409 set-token-used` after one act — select again, since the set
may have changed), and expires after 10 minutes (`409 set-token-expired`).
The host keeps at most 64 pending sets in memory, the oldest evicted; a host
restart forgets them (`404 set-token-not-found` — select again).

The results document is the CLI's `--json` shape: `verb` names the verb as
the CLI does (`stop`, `pause`, `resume`, `drain`, `close`, `label`, and
`budget` for `POST /v0/runs/limits`) and `dry_run` is always `false` (a set
act acts; plan with a single Run's `dry_run` or the CLI's `--dry-run`).
Each Run of the set answers on its own, in set order: the verb's past tense
(`stopped`, `paused`, `resumed`, `drained`, `closed`, `labeled`, a limits
direction), `unchanged`, or `refused` with the error object a single-Run
route would have answered (including `engine_error` when the agent's own
verb refused). A Run that ended since the selection is its own `run-ended`
refusal; the rest act. A Run whose verb committed is never reported as
refused: if its Fleet row cannot be read back, its result carries no
`instance` but the agent's name as `agent`. A lifecycle result with
`"acts_on": "calls"` acted on the Run's model calls only (see [lifecycle
verbs on a Run](#lifecycle-verbs-on-a-run)). Stops and drains run their windows one after another, so a set's
worst case is the sum of its windows.

## Documents and versions

Every JSON payload carries `schema_version`, and the stamping is honest about
its family. Documents that wrap an engine payload (the Fleet row, the config
reads) reuse the engine's own version — the same number the CLI's identical
shape carries. Documents that are Control-API originals (`/v0/version`, the
status and capabilities wrappers) stamp the Control-API document family
(currently 1) under the `unstable` marker. A client checks the marker, not a
changelog, to know what it is talking to:

```json
{
  "api": "hekma-control-api",
  "version": "v0",
  "stability": "unstable",
  "schema_version": 1,
  "host_version": "0.2.0",
  "engine": {
    "event": 1,
    "fleet": 2,
    "usage": 1,
    "budget": 1,
    "log": 1,
    "run": 1
  },
  "log_capture": "full",
  "features": [
    "include-verbs",
    "include-rate",
    "include-latched",
    "run-dry-run",
    "calls-summary",
    "runs-resolve",
    "events-kinds",
    "sse-holds-host"
  ]
}
```

`host_version` is a top-level field — it describes the HOST build you are
talking to; the `engine` object carries only the engine's payload-family
versions. `log_capture` names the engine's capture posture (`full`,
`metadata`, or `off`) — the self-description that tells you what
`output.log` holds and which capture surfaces serve, without a failed
round-trip. `features` (since 0.13.0) lists the
[live-view additions](#live-view-additions-since-0130) this host serves.

## Errors

Every error is a versioned JSON body — never a bare status, on any failure
class:

```json
{ "schema_version": 1, "error": { "kind": "not_found", "message": "…" } }
```

An `error` may also carry a finer `"code"`. Authentication adds one on every
route (`unauthorized`, `forbidden`, `credential-revoked`, `credential-in-url`,
and `store` when a credential cannot be checked). These route families add
their own: the Run and Policy routes (see [Runs](#runs)), the call records
(`/v0/calls`: `call-not-found`, `invalid-cursor`, ...), the binding routes and `/v0/proxy`, an
agent start that key custody refuses (`409 custody-refused`),
`PUT /v0/retention` (`invalid-retention`, including a `413` for an oversized
body), `PATCH /v0/sweep` (`invalid-sweep`), the event stream (`/v0/events`:
`invalid-selector`, `invalid-kinds`, `invalid-cursor`, `cursor-below-retention` and
`cursor-past-tail`), the 0.13.0 additions (`invalid-include`, `invalid-by`,
`invalid-suffix`; see [below](#live-view-additions-since-0130)) and the upgrade route (`POST /v0/host/upgrade`:
`upgrade-unsupported`). Any other refusal carries no `code`: branch on `kind`.

When the failure is an engine error, the `error` object also carries the
engine's **typed** error — the additive `engine_error` field — so a client
that links the engine (the `hekma` CLI does) rebuilds the engine's own error
value and renders exactly what it would have rendered in-process:

```json
{
  "schema_version": 1,
  "error": {
    "kind": "not_found",
    "message": "no Agent Instance named 'ghost' is registered",
    "engine_error": {
      "schema_version": 1,
      "family": "engine",
      "variant": "NotFound",
      "fields": { "name": "ghost" }
    }
  }
}
```

`family` is `engine`, `registry` or `config`; `variant` and `fields` mirror
the engine's error type (nested parts — a store or process-control cause —
are `{"variant","fields"}` objects; an I/O cause is carried as its message).
A client that does not know a variant falls back to `kind` and `message`.

A resume of an agent that is `running` is refused as `409 conflict` (an
`InvalidTransition` engine error): there is nothing to resume. When a budget
`pause` on the agent's own Run still parks its calls, the `error` object
also carries `still_parked`, a sentence saying so and that raising or
clearing the ceiling lifts it (`hekma budget set`), and ends its `message`
with the same sentence. An Operator `hold` on the agent's own Run is said the
same way, with `hekma release <run-id>`, beside the budget sentence when both
stand and alone when only the hold does. The sentence has three wordings: where the budget
could not pause the agent it names the ceiling and says `hekma agent resume`
cannot lift it; where every `pause` is still pending it names the ceiling, or
pausing the agent and then resuming it; with a mix it names the ceiling only. It is on `POST /v0/instances/{name}/resume`,
`POST /v0/runs/{id}/resume` and each refused result of `POST /v0/runs/resume`;
it is absent on any other refusal, and on a running agent nothing parks.

That promise covers the ROUTING and EXTRACTION failures too: an unmatched path
is an envelope `404` (`not_found`), a known path with an unsupported method is
an envelope `405` (`method_not_allowed`), and a body the extractors reject
answers the envelope with the rejection's own status — `400` for unparseable
JSON, `415` for a body without a usable content-type, `422` for JSON that
parses but does not fit the route's type. All of them sit behind the auth
layer: without a valid bearer, any path answers `401` first.

| `kind` | Status | When |
|--------|--------|------|
| `unauthorized` | 401 | Missing or wrong bearer (with the `WWW-Authenticate: Bearer` challenge) — including an ambiguous request carrying MULTIPLE `Authorization` headers (refused, never first-wins; the scheme itself is case-insensitive per RFC 9110) |
| `forbidden` | 403 | A valid credential whose class the route's family does not allow (for example a Run Key, refresh credential or announce credential on an Operator route; an announce credential on run open, limits or refresh; or the operator bearer on `POST /v0/runs/refresh`, `POST /v0/runs/announce`, `POST /v0/runs/{id}/heartbeat` or `POST /v1/metrics`), or a Run Key outside its subtree (`run-out-of-scope`) |
| `unavailable` | 503 | No credential could be issued: the operating system's random source failed (`credential-unavailable`) |
| `invalid_body` | 400 | A body/query failed validation: malformed JSON, a non-object body on start/stop/drain, `kind`+`manifest` together, `window_secs` out of bounds, malformed cursor, a RELATIVE `manifest` path, an unknown memory kind or restart policy, a `disposition`/`force` value outside its set |
| `invalid_body` | 415 / 422 | A body the extractors reject: no usable content-type (415), or JSON that does not fit the route's type (422) |
| `invalid_name` | 400 | The instance name is not a legal name |
| `not_found` | 404 | The instance does not exist — or the path matches no route |
| `method_not_allowed` | 405 | The path exists but the method does not |
| `conflict` | 409 | The action contradicts the instance's state (stop on a stopped instance; remove a running one) — or the adapter's own lifecycle command refused it (a pause/resume/drain command that exits nonzero, cannot spawn, or overruns its bound; the instance's state is untouched and the error names the rendered command) |
| `conflict` (code `custody-refused`) | 409 | A start that [key custody](run-keys.md) refuses, before any state changes: an `engine-observed` agent with no held provider key, a second delivery of the held key (another leaf, a pass-through provider variable or the launch environment), or an origin that cannot be pinned beside it. The message is the remediation (never a key value); change the configuration and start again |
| `cursor_invalid` | 409 | The cursor contradicts the record: the per-instance pull's cursor PAST the family's committed count, an export cursor below the outbox's retained floor or PAST its committed tail, or an export ack past the tail — the engine's truncation/retention guards, surfaced verbatim (never a clamp) |
| `internal` | 500 | Something failed on the host side; the message names it |

## Events

Two complementary surfaces, composed the engine's documented way — **subscribe
first** (the SSE stream), then act, then pull the durable record.

**Live — `GET /v0/events` (SSE).** One engine event bus subscription per
connected client; each event rides one `data:` frame whose payload is the
engine's own kind-tagged JSON (`{"kind":"transition",…}`,
`{"kind":"budget_breach",…}`, `{"kind":"usage_update",…}`, and
`{"kind":"run",…}` for a Run created, ended or changed, and
`{"kind":"secret_revealed",…}` when a custodied provider key is revealed,
naming the instance and the secret, never its value, and one
`{"kind":"recovery",…}` when a host start reconciled what the previous host
left; see [hosting](hosting.md)) — never re-shaped.

**Run context on `usage_update` and `budget_breach`.** These two kinds carry
the context their Run had when the event committed, beside their usual
fields. Each field is left out when it is empty or unknown, and an event an
older build committed has none of them:

| Field | On | Value |
|---|---|---|
| `control_depth` | both | The Run's Control Depth: `observed`, `wire`, `announced` or `supervised`. |
| `policies` | `usage_update` | The names of the Policies that supplied the Run's limits (`default` counts), sorted. |
| `policy` | `budget_breach` | What supplied the breached limit: the Policy's name, `default`, or `explicit` for a limit set on the Run, its agent or its Caller. |
| `labels` | both | The Run's labels as `[key, value]` pairs sorted by key: **bound and Caller labels both**. |

The same fields are in the `GET /v0/export` outbox rows, which sit in the
state database until acknowledged, and the OTLP exporter reads them as its
attributes ([telemetry](telemetry.md#the-exposition-otlp-metrics-v2)). Caller
labels are values a client sets, and these two kinds carry them; the `run`
event's `labels` carry bound labels only.

Every event frame also carries `id: <seq>` — the event's position in the
global outbox, the same `seq` `GET /v0/export` serves. A client that falls
behind the bus gets an in-stream `{"kind":"lagged","skipped":N}` frame
naming the gap and the stream continues at the current tail (the skipped
events stay readable in the durable logs — the cursor pull is the lossless
heal; lag is surfaced, never silent; the `lagged` frame carries no `id` —
it is a gap, not an event). The stream ends when the engine is gone **or
the API shuts down** — a client sees the connection close and can
reconnect; the engine is unaffected. (The end fires even if the shutdown
already fired before the stream's first poll — a late subscriber is never
left hanging.) An idle stream carries an SSE comment line every 15 seconds,
the keep-alive; `hekma events` and `hekma top` treat a stream that sends
nothing for 45 seconds as a connection that died without closing.

**Resume — `Last-Event-ID: <seq>`.** A reconnect that presents the last id
it saw is validated BEFORE streaming: a seq below the outbox's retained
floor answers `409 cursor-below-retention`, one past the committed tail
`409 cursor-past-tail` (typed, never clamped — the export contract's
rule). The server subscribes to the live bus first, then replays the
outbox rows with `seq > N` through the active Selector filter, reading
them in bounded batches as the client drains them (a long backlog is never
held in memory at once), and hands over to live delivery dropping live
seqs the replay already read — no duplicate, no gap at the seam. If a
later replay batch can no longer be read (the outbox's floor moved past it
mid-replay), the stream sends one `{"kind":"replay-error",…}` frame (no
`id`) and closes; reconnecting with the last id received then gets the
typed `409`. Without `Last-Event-ID` nothing is replayed or deduplicated:
every live event is delivered as published.

**Filter — `?selector=key=value[,…]`.** With a Selector only events whose
subject Run currently carries every term (bound or caller labels alike)
are delivered: Run events by their run id, usage and breach events by
theirs, a transition by its instance's process-owning Run (the newest
one, so the `stopped` transition that follows a Run's end still matches). Events
that name no Run (`policy`, `breach_default_upgraded`) are delivered only
without a Selector. The filter reads the subject Run's CURRENT labels —
the in-memory snapshot first, one read-only store read when the Run has
ended (ended Runs keep matching until compaction). Honest limitation, by
design: labels-at-event-time is not stored anywhere, so the filter cannot
see it. A failed filter read surfaces a `{"kind":"filter-error",…}` frame
(no id) and drops that one event — surfaced, never a silent skip. A
malformed `selector` is the `400 invalid-selector` envelope.

**Filter — `?kinds=transition,run,…` (since 0.13.0).** Only events of the
listed kinds are delivered; it combines with `?selector=` (an event must pass
both) and with `Last-Event-ID` (the replay is filtered the same way). The
kinds are the engine's event kinds: `transition`, `budget_breach`,
`usage_update`, `run`, `policy`, `breach_default_upgraded`, `credential`,
`binding`, `secret_revealed`, `proxy_setting` and `recovery`. The stream's
own frames (`lagged`, `filter-error`, `replay-error`) are always delivered.
An unknown kind, or a `kinds` with none, is the `400 invalid-kinds`
envelope, naming the kinds this build knows. A client checks that
`GET /v0/version`'s `features` lists `events-kinds` first: an older host
ignores the parameter and delivers every kind.

**An open stream holds an auto-started host (since 0.13.0).** While a stream
is open the host counts it as a request in flight, so an
[auto-started host](#the-local-endpoint-every-serve) does not idle out under
a live view. The hold lasts at most 8 hours from when the stream opened;
`GET /v0/host`'s `event_streams` says how much is left.

**Durable — `GET /v0/instances/{name}/events?cursor=…`.** The engine's
`resync` batch for one instance, verbatim: family-major, cursor-lossless, read
from one database snapshot (`torn_tail_skipped` stays in the payload and is
always `false`). The
first pull may omit the cursor (from the beginning); every batch carries the
cursor to present next. Replaying a consumed cursor is idempotent, and a
cursor PAST the family's committed count is a `cursor_invalid` 409 —
the engine refuses rather than guess.

## The global outbox export (for ephemeral hosts)

The per-instance pull above heals one instance's family. A Host on an
**ephemeral disk** (a container that dies with the machine) needs the other
half: one durable record of EVERY committed event — transitions, budget
breaches, usage updates, across ALL instances — that survives the host's own
death, is bounded, and can be consumed with an acknowledgement. That is the
engine's global outbox: a table in the state database, written in the same
transaction as each committed transition, breach and usage update (so it
never holds an event that did not commit, and never misses one that did), in
commit order, which is also the event bus order. Every record carries a
`seq` that only ever increases, across restarts and across every engine
process that shares the state directory.

**Pull — `GET /v0/export?cursor=&limit=`.** One bounded batch of outbox
entries in seq order:

```json
{
  "schema_version": 1,
  "events": [
    {
      "schema_version": 1,
      "seq": 7,
      "event": {
        "kind": "transition",
        "schema_version": 1,
        "instance": "worker",
        "prior_state": "starting",
        "new_state": "running",
        "cause": { "kind": "adapter-ready" },
        "at": "2026-10-19T12:00:00Z"
      }
    }
  ],
  "cursor": { "seq": 7 },
  "torn_tail_skipped": false,
  "blank_lines_skipped": 0,
  "retained_from": 1
}
```

- **The default pull resumes from the durable ack.** With NO `cursor` query
  parameter you get everything AFTER the highest acked seq — the
  give-me-whats-new pull. From-zero backfill is explicit:
  `?cursor={"seq":0}` (URL-encode the JSON). A malformed cursor parameter is
  a `400 invalid_body`.
- **`events` carries entries with `seq` strictly greater than the request
  cursor**, bounded by `limit` (default 500, hard cap 10 000 — larger values
  are clamped, never refused). `limit` must be a positive whole number
  (`>= 1`): a non-numeric, negative, or oversized value — and `limit=0`,
  which would otherwise silently deliver the default batch — is a
  `400 invalid_body` inside the versioned envelope. An empty `events` array
  means you are caught up; the batch's `cursor` is the position to hand to
  the next pull (or to the ack).
- **`retained_from`** is the seq of the outbox's first RETAINED entry. The
  outbox is bounded (compacted at append time): the acked prefix is
  dropped first, and only if the cap is still crossed the oldest UN-ACKED
  entries too — never the very last entry (the cap counts stored event
  bytes, 30 MB), and every un-acked eviction is announced on the host's stderr.
  A Host that pulls regularly never loses an un-acked event; a Host that
  goes silent past the cap does, honestly.
- **`torn_tail_skipped`** and **`blank_lines_skipped`** stay in the payload
  for compatibility with the earlier file-backed outbox and are always
  `false` and `0`: the outbox lives in the state database, where a crash
  cannot tear a record.

**Refusals — `409 cursor_invalid`, never a clamp.** A cursor below the
retained floor (its entries were rotated away — serving it would silently
skip them; the lossless rule: anything at `retained_from - 1` or above is
servable, because its window starts at the first retained entry) and a
cursor past the committed tail (the outbox never committed that far) are
both typed 409s whose message names both counts. Reset to
`{"seq":0}` deliberately if losing the rotated-away prefix is intended —
the engine never guesses.

**A pre-upgrade journal that cannot be read is loud.** If the one-time
import finds an `outbox.jsonl` it cannot verify (an unparseable
newline-terminated line, a wrong-shape record, or a duplicate/decreasing
`seq`), the engine refuses to open rather than mint seqs from an unverified
history. To recover: quarantine the file by renaming it, open the engine
again (the outbox then starts above the ack cursor), and re-sync the families
with the per-instance `events` pull, which remains the complete heal.

**Acknowledge — `POST /v0/export/ack`** with `{"seq": N}`: everything at or
below `N` is consumed and becomes compaction-eligible. The ack is
MONOTONIC (`max(current, given)` persisted) — a re-ack and a backward ack
are no-op successes that return the cursor AS PERSISTED, so a client can
read back its own idempotence:

```json
{ "schema_version": 1, "seq": 7 }
```

An ack past the journal's committed tail is the same `409 cursor_invalid`
refusal — an ack is a claim about entries that exist. The ack cursor is
durable (stored in the state database with the outbox): it survives a host
restart, and the default pull resumes from it.

**Ordering, stated plainly.** Seq order is commit order, for every engine
process sharing the state directory (`hekma serve` and any CLI command): the
sequence lives in the one database they share. A usage update and the
breaches it fires commit together, so they take consecutive seqs, followed by
the transition a `pause` or `stop` breach causes.

**Upgrading from a file-backed outbox.** The first open of an engine with
the state-database outbox imports `outbox.jsonl` and `outbox-ack.json` once —
every retained entry keeps its seq, the ack carries over, and the next event
continues above both — then renames them `*.migrated`. A Host cursor held
across the upgrade stays valid.

## The cooperative caveat (read this before exposing it)

The API is served **from the host process itself**: every request runs on the
host's runtime, next to the supervision loop and the shutdown drain. A slow or
stalled client can hold host work the same way a slow CLI invocation can. v0
is operator tooling for a trusted operator or a local dashboard — **not** a
multi-tenant service. Beyond loopback it requires TLS, but there is still no
rate limiting and no request isolation in v0: do not expose it on a public
interface.

Two capabilities deserve to be spelled out:

- **The bearer is operator-grade trust.** The `manifest` source on
  `POST /v0/instances` points the host at an `adapter.toml` on disk and the
  host LAUNCHES the adapter it names — so a bearer holder can direct the host
  to execute any adapter-shaped binary the host process can read, on any path
  the request names. That is precisely what the API is for (it supervises
  agents), and precisely why it is loopback tooling: whoever holds the bearer
  holds the host's launch authority.
- **A local dashboard needs CORS, which v0 does not send.** Browser pages
  cannot call this API from another origin without CORS headers; driving the
  API from a web UI today means a local proxy on the same origin. CORS is an
  additive 0.x decision deferred until a real in-tree dashboard Host exists —
  not a gap you should paper over with credentials.

On shutdown the API stops accepting first, the open SSE streams end, and only
then does the agent drain run — so a client always sees the API go away before
agents stop. Two bounded-degradation facts about requests, stated plainly:
a long-window `stop` (up to 86 400 seconds) holds its HTTP connection until
the ladder finishes — and the drain RE-ISSUES stops, so even a request that
never sees its response converges on the same outcome; and a connection still
held past the shutdown's 1-second graceful window (a stalled request body, a
non-cooperative client) is ABORTED at that bound, with the abort noted on the
host's stderr — never a silent hang.

## A two-terminal smoke

```bash
# Terminal 1: the host (secret via env; or put CONTROL_BEARER in secrets.toml).
# The local endpoint and its token are in <state-dir>/control.json as well.
CONTROL_BEARER="s3cret" hekma serve --listen 127.0.0.1:8477 --bearer-secret CONTROL_BEARER

# Terminal 2: drive it
curl -s http://127.0.0.1:8477/v0/version                                     # 401
curl -s -H "Authorization: Bearer s3cret" http://127.0.0.1:8477/v0/version   # 200
# The compiled-in `mock` kind registers on every machine but has no launch
# command — to drive start/stop for real, register a manifest adapter (an
# ABSOLUTE path to its adapter.toml directory) instead of `kind`.
curl -s -H "Authorization: Bearer s3cret" -H "Content-Type: application/json" \
     -d '{"name":"worker","kind":"mock"}' http://127.0.0.1:8477/v0/instances # 201 + Location
curl -s -N -H "Authorization: Bearer s3cret" http://127.0.0.1:8477/v0/events # live SSE frames
curl -s -X POST -H "Authorization: Bearer s3cret" \
     -d '{"window_secs":30}' http://127.0.0.1:8477/v0/instances/worker/stop  # 200 (running) / 409 (registered only)
```
