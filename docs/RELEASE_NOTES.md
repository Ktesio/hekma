---
title: Release Notes
description: Generated release summaries, asset tables, checksums, and changes for published Hekma versions.
---

# Release Notes

Release notes are generated when a version tag is published.

The tag workflow updates the GitHub Release immediately and then opens a pull request that refreshes this file and the root `CHANGELOG.md`.

> **Shipped in v0.12.0 — `hekma-host` publishes to crates.io (0.1.0), and `hekma-adapters-hermes` moves to 0.3.0.** The `hekma` CLI depends on `hekma-host` (for `hekma serve`), so it joins the libraries on crates.io at 0.1.0, its own version line (`GET /v0/host`'s `host_version` and the OTLP `service.version` report it). `hekma-adapters-hermes` 0.3.0 has no change of its own: its adapter implements `hekma-adapter-api` 0.3's trait.

> **Shipped in v0.12.0 — Gemini CLI's Login with Google, tried under the `acp` kind (2026-12-12).** Gemini CLI `0.73.0` stays `characterized` for turns: ACP `session/new` takes its auth method only from its settings (not from `GOOGLE_GENAI_USE_GCA`); with Login with Google selected in the Agent Home it did not answer the handshake in time, and outside Hekma Google refused the client for Gemini Code Assist for individuals (no Cloud project set). The gallery page documents the API-key path (`agent.GEMINI_API_KEY`) and what happened with Login with Google.

> **Shipped in v0.12.0 — GitHub Copilot CLI and Claude Code (through a third-party adapter) run-verified under the `acp` kind; Gemini CLI's launch and handshake checked.** GitHub Copilot CLI `1.0.126-2` (`copilot --acp`; it updates itself, and `1.0.84-4` passed the same run earlier that day) and Claude Code through the third-party adapter `@agentclientprotocol/claude-agent-acp` `0.117.1` (bundling Claude Code `2.1.341`; the adapter is the operator's supply-chain choice, not Anthropic's or Hekma's, and prompts bill the signed-in account) each completed register, start, a full prompt turn, pause, resume and a clean stop on 2026-12-12. Neither writes `KTESIO_USAGE` lines and Hekma takes only their context-grain `usage_update`, so their token and cost cells stay `—`. Gemini CLI `0.73.0` (`gemini --acp`) launched and answered `initialize`, but with no Gemini sign-in its `session/new` answered `-32000`, so no turn is verified. New skip-unless-present smokes (no prompt) and opt-in turn smokes cover both run-verified agents. The gallery snippets now register before `config set`, which refuses a name that is not registered. A known defect is documented: `hekma agent show` and `list` say no context usage was reported for a Service-Host-supervised agent even after it reported one.

> **Shipped in v0.12.0 — a set `resume` or `release` lifts a child whose holder the same set lifts.** `hekma agent resume --selector …` or `hekma release --selector …` over a held Run and a child held only by it used to refuse the child (exit 4) while `hekma run show` read it `active`; it now answers `resumed` or `released` like the others, in either set order, and `--dry-run` plans it so. A child with a holder outside the set, or whose holder's act did not free it, is still refused. Engine surface within `hekma-engine` 0.12.0: additive, `Engine::plan_run_verb_in_set`, `Engine::plan_disposition_in_set`.

> **Shipped in v0.12.0 — a resume says an Operator `hold` on the agent's Run still parks its calls.** `hekma agent resume` (by name, Run id or Selector, and the Control API's resume routes) answered `resumed` with no `still_parked` while an Operator `hold` on the agent's own Run still parked its calls through the metering proxy. The answer now says so, names the Run and gives `hekma release <run-id>`, beside the budget `pause` sentence when both stand (where only the agent's Run Key reaches the proxy, it names the calls the agent makes with that key); with no hold standing it is unchanged. It also no longer says calls are parked when a reject or a breach latched under `block` refuses them, and a refused resume of a running agent (`409`) now names an Operator `hold` too, with the budget `pause` or alone. Engine surface within `hekma-engine` 0.12.0: none new.

> **Shipped in v0.12.0 — what `reroute --off` and `release` say is true.** `hekma reroute <run> --off` now says `cleared its own reroute` when it cleared one and `had no reroute of its own; nothing changed` when none was stored (it said "rerouted" and "already rerouted"), and names a Run above that is still set to send the Run's calls to a route, in a `qualifier` a `reroute` off now carries on any Run (a hold or reject above can still win over that route); the `--json` outcome tokens are unchanged. On a Run whose own Run Key was revoked, `release` and `reroute --off` now name each hold or pause that still parks calls made later with a new Run Key, with what lifts it (they said "not held"); `--dry-run` words what will stand after the verb, and a set words each Run's answer once the whole set has acted (a set's `--dry-run` still words each Run from the state before the set acts).

> **Shipped in v0.12.0 — doc corrections: what the lifecycle verbs' refusal names, and which Runs they act on.** On a Run with no wire path, the refusal of `pause`, `resume`, `stop` and `drain` names `hekma run close` for all four verbs, not only for `stop` and `drain`; the refusal that names `hekma hold`, `release` or `reject` also reaches a keyless Run with a keyed Run beneath it; and the verbs act on the calls of a Run with a wire path and no process (a child Run only when its parent has one), not of any Run that owns no process.

> **Shipped in v0.12.0 — `hekma agent pause|resume|stop|drain` on a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key says what acts on them.** The refusal no longer says none of the Run's calls pass through the metering proxy (its calls do, with its Run Key, or those of a Run beneath it do): it says the verb acts on a Run's calls only for a Run with a wire path, and names `hekma hold`, `release` or `reject`, which act on those calls, and `hekma run close`, which ends the Run. The exit code is unchanged. The commands, runs and Control API pages say the same.

> **Shipped in v0.12.0 — a set `resume` or `release` says what still parks a Run after the whole set has acted.** Each Run's `still_parked` is written once every Run of the set has acted, so a Run is no longer told its calls stay parked for a hold or a pause the same set lifted (the single-Run answers are unchanged). Engine surface within `hekma-engine` 0.12.0: additive, `Engine::parked_now`.

> **Shipped in v0.12.0 — doc corrections: an `observed` Run's Lease, and the Selectors entry.** The commands reference, the Control API page and the runs page no longer list an `observed` Run among Runs with no Lease (it holds one, a heartbeat that a hold does not count), and the Selectors entry no longer says a child Run's calls cannot be held or rejected.

> **Shipped in v0.12.0 — what `release` and `reroute --off` say when nothing reaches the proxy.** `release` and `reroute --off` no longer say an `observed` Run has no Lease (its Lease is only a heartbeat), and a Run that never held a Run Key is no longer told a parked call was made with its key.

> **Shipped in v0.12.0 — two refusal messages of `hold`, `reject` and `reroute` corrected.** An `observed` Run's refusal no longer says it holds no Lease (its Lease is only a heartbeat), and on an agent's own Run the way out names the verb typed.

> **Shipped in v0.12.0 — a refused hold under `--json` prints the results document.** A `hekma hold|release|reject|reroute <run-id> --json` the Service Host refused printed only the error on stderr; it now prints the document with one `refused` row, and keeps the exit code.

> **Shipped in v0.12.0 — a hold-family set answers `held`, `released`, `rejected` and `rerouted`.** A Selector's hold, release, reject or reroute, and the Control API's set routes, used the bare verb as each row's `outcome`; they now answer in the past tense, as one Run does.

> **Shipped in v0.12.0 — doc corrections: a raised ceiling does not resume a paused agent.** Raising or clearing the ceiling of an agent a budget `pause` paused drops the breach but leaves it paused, its calls parked until `hekma agent resume`. The pages also now say what `release` does on an `observed` Run, what a refused hold names, and that a failed host stop can leave a detached agent running.

> **Shipped in v0.12.0 — `stop` and `drain` of a Run with a wire path and no process end it `stopped` or `drained` (hekma-engine 0.12.0).** `hekma agent stop` and `drain` on a Run that owns no process and has a wire path (a child Run whose parent has one, a binding's Run, an announced client) used to record the end cause `closed`, the same as a client closing its own Run, so the two could not be told apart. They now record `stopped` and `drained`, by run id, through a Selector and over the Control API. A `run close` still records `closed`, and a Run beneath that the stop ends reads `parent-ended`. The reject and the end are now one write. Additive engine surface: `Engine::end_run_for_verb` (and its blocking twin), `RunLifecycleVerb::end_cause`.

> **Shipped in v0.12.0 — a quiet Run with no Lease is marked `silent` with cause `idle` (hekma-engine 0.12.0).** The sweep recorded `lease-expired` for every Run it marked `silent`, even one that never held a Lease (a binding's Run, a hint child, or, under the `wire-and-children` sweep scope, an opened child). The `status-changed` event's cause is now `idle` for those; a Run whose Lease lapsed still reads `lease-expired`. Nothing else about the sweep changes.

> **Shipped in v0.12.0 — a Selector verb over Runs with a wire path and no process says it acted on their model calls (hekma-engine 0.12.0).** `hekma agent stop|pause|resume|drain --selector` printed `(agent ?: ?)` for a Run with a wire path and no process. The row now reads, for example, `Run <id> stopped (its model calls; the process keeps running)`, naming the agent for a Run inside one, and `--json` and the Control API carry `acts_on: "calls"` (and `agent`) on it. An agent that could not be read back after its verb is named rather than printed as `?`.

> **Shipped in v0.12.0 — doc corrections: the open-Run caps and when a kept Run returns to `active`.** A Run's subtree cap counts every open Run in it, whoever opened it (only a Caller is refused), and the `too-many-children` message no longer says the Runs were all Callers'. A kept `silent` Run returns to `active` at a following sweep tick, at most 500 a pass, unless its own calls are parked.

> **Shipped in v0.12.0 — hold, release, reject and reroute work on any Run whose calls reach the proxy (hekma-engine 0.12.0).** `hekma hold`, `release`, `reject` and `reroute` were refused on any Run with no wire path, which left a self-reported agent's own Run and the Runs inside it unable to be held or released by themselves, even though their Run Keys reach the metering proxy and an agent's pause already parked their calls. They now act on a Run with a wire path, a Lease or an active Run Key, or with such a Run beneath it. For a Run with no wire path they act only on the calls made through the proxy with its Run Key, and the answer says calls sent straight to a provider are not held. `release` and `reroute --off` are never refused for a missing key, so a hold whose key was revoked can still be released. A Run that reaches the proxy by none of those, such as an `observed` Run known only from its telemetry, and an ended Run are refused, with the reason named. `hekma release` on a paused self-reported agent's Run says the calls it makes through the proxy stay parked, or names the paused agent for a Run inside it. Breaking engine surface within 0.12.0: `DispositionOutcome` gains `qualifier`; additive: `Engine::plan_disposition`.

> **Shipped in v0.12.0 — `hekma budget set --dry-run` shows what a Run with no agent would breach (hekma-engine 0.12.0).** The dry run used to leave out the breach a lowering would fire on a binding's, announced or wire Run. It now asks a Service Host that is already running for its plan and lists what would fire (it starts none to plan; the first command after an upgrade may start one to migrate the state database, as every read-only command does). With none running it falls back to the state-directory plan and says on stderr that a breach on a Run with no agent is not shown.

> **Shipped in v0.12.0 — doc corrections: a budget pause that could not pause an agent, and a stop that failed.** An agent's budget `pause` lifts when an Operator resumes the agent it paused (raising the ceiling leaves that agent paused, its calls parked until the resume); where the budget could not pause the agent, it lifts when the ceiling is raised or cleared (the pages said only a resume). A normal host stop stops every agent through the bounded ladder, but a stop that fails prints `NOT stopped … it may still be running`, exits `0` and can leave a detached agent for the next host to adopt.

> **Shipped in v0.12.0 — ending a Run ends every Run beneath it (hekma-engine 0.12.0).** Closing a parent Run used to leave its child Runs open, with their keys still valid, unless the parent was a supervised agent. Now any end of a Run ends every Run beneath it, whether opened, named by an `x-hekma-run` hint or announced, and revokes their keys. Ending a held Run therefore ends what it held. So that a quiet parent does not take a busy child with it, the sweep keeps a Run while one beneath it is busy, held or paused, and a Selector `stop` or `drain` over a parent and its child reports both as done.

> **Shipped in v0.12.0 — a refused resume says what parks the agent's calls (hekma-engine 0.12.0).** An agent a budget `pause` could not pause stays `running`, and resuming a running agent is refused (exit `4`, HTTP `409`). That refusal now says the agent's calls are parked by the budget and what lifts them, whether the resume was by name, run id or Selector: raising or clearing the ceiling with `hekma budget set`, or, for a `pause` still pending, pausing the agent and then resuming it (where the budget could not pause the agent only the ceiling does, and the refusal says a resume cannot); the Control API's `409` carries the sentence as `error.still_parked` and at the end of `error.message`. A refusal where no budget `pause` parks its calls is unchanged. The docs no longer say every resume says so: a resume that goes through does. Additive engine surface within 0.12.0: `Engine::parked_when_resume_refused`.

> **Shipped in v0.12.0 — pausing an agent parks its calls at the metering proxy (hekma-engine 0.12.0).** A paused agent no longer spends: the proxy parks every call made for its Runs, by the agent (whose process keeps running under Windows' best-effort pause), a helper outside its paused process group, or another tool holding one of its Run Keys, until the agent resumes. A budget `pause` parks them too: your resume lets a paused agent's calls through, and where the budget could not pause the agent they wait until the ceiling is raised or cleared (`state.db` migrates one way to schema 32 to record which; a `pause` latched before the upgrade on an agent that is not paused is recorded as resumed and parks nothing, as before). A drain still lets the work in hand make its calls, a cooperative resume command can make its own, and `hekma release` says when calls stay parked. Stopping the paused agent refuses them instead; none is forwarded. Breaking engine surface within 0.12.0: `DispositionOutcome` gains `still_parked`; additive: `Engine::parked_after_resume`.

> **Shipped in v0.12.0 — an agent's pause holds every Run it started (hekma-engine 0.12.0).** While an agent is paused, a release of any Run it started is refused, naming the paused agent, until the agent resumes. (Closing a Run ends the Runs beneath it: see "ending a Run ends every Run beneath it" above.)

> **Shipped in v0.12.0 — doc corrections (hekma-engine 0.12.0).** `hekma run retention` shows the Runs a cut-short first pass compacted instead of `no pass yet`. The docs now say what a hold and an agent pause cover, when a child Run ends, what a host stop, an upgrade and a crash do to a detached agent (paused or not), and that the Service Host supervises an agent after the command that started it exits.

> **Shipped in v0.12.0 — the CLI asks before a limit change that bites at once (hekma-engine 0.12.0).** Before `hekma budget set` or `hekma policy create|change|delete` leaves a ceiling at or below a Run's usage, the CLI shows each Run that would breach, the usage against the new ceiling and what the Breach Action does to the next call, and asks `Continue? [y/N]` on a terminal. `--yes` skips the question; with no terminal the warning goes to stderr and the change goes ahead. `--dry-run` and the Control API never ask; a Policy `--dry-run` lists the Runs it would breach. `Engine::plan_policy_breaches` and `plan_policy_delete_breaches` are new.

> **Shipped in v0.12.0 — budget changes act at once on a Run with no agent (hekma-engine 0.12.0).** On a binding's Run, or any Run with no agent of its own, raising or clearing the ceiling now lifts a `pause` or `block` breach and the next call is served (the calls stayed parked or refused until the Run ended), and lowering it below the usage breaches at once instead of after one more billed call.

> **Shipped in v0.12.0 — a compacted Run keeps whether it was priced (hekma-engine 0.12.0).** A compacted Run that had no cost and no Rate now shows `—` in `hekma run show`, with a `null` `cost_micros` in JSON and in the `410` `compacted_run` body, instead of `$0.00 (estimated)`. `state.db` migrates one way to schema 31; an older compacted summary with a zero cost keeps `$0.00` and says it may be an unpriced Run (`pricing_known: false`). Engine surface within 0.12.0: `CompactedRun.cost_micros` is `Option<i64>`, `CompactedRun.pricing_known`, `RunView::priced()`.

> **Shipped in v0.12.0 — upgrade hand-over fix (hekma-engine 0.12.0).** `hekma serve --upgrade` now hands the new host every agent released to its Shim, including one the old host had adopted after a restart (it was skipped and left unwatched). The new host's `took over` notice counts and names only the agents it holds, and names any it did not reconnect. `HostRecovery` gains `skipped`.

> **Shipped in v0.12.0 — what a detached agent survives (hekma-engine 0.12.0).** `hekma agent start --detach` now says that a detached agent survives a crash or a kill of the host, and that a normal host stop ends it unless it runs in its own Shim with Handoff Mode on (an in-place upgrade ends it unless it runs in its own Shim). A Run held by its parent names the real remedy, `hekma release <run-id>`. Doc corrections: which Control API errors carry `error.code`, what a refused or stalled upgrade points at, and when the bypass provider-host list is re-composed.

> **Shipped in v0.12.0 — host lifecycle fixes (hekma-engine 0.12.0).** `hekma-host` now takes `--handoff`, `--no-handoff`, `HEKMA_HANDOFF` and `HEKMA_SHIM=1` like `hekma serve`. `GET /v0/host` and `POST /v0/host/upgrade` carry `schema_version`, and `GET /v0/host`'s `recovery` carries its `kind`. Reconnecting to detached agents records a `recovery` event of its own, with their count in `runs_detached` (the started notice also names them; after an in-place upgrade, the `took over` notice does). After a hard kill, a call already released from a hold closes as `crash`/`pass`, and a call parked across UTC midnight still closes as `hold`. The docs now say who survives a stop, an update and an upgrade, and that a hard kill can lose the metering proxy's per-call batch being collected (250 ms or 512 records) and what is queued behind it, and a power loss can lose committed transactions too.

> **Shipped in v0.12.0 — retention and compaction corrections (hekma-engine 0.12.0).** `GET /v0/runs/{id}` on a compacted Run answers `410` `run-compacted` with the summary `hekma run show --json` prints under `compacted_run` instead of `404 run-not-found`. The retention pass runs wherever the engine runs, once at start and then about daily, with the metering proxy on or off (it ran only inside the proxy's sweeper); a window you change waits for the next pass. Every refused `PUT /v0/retention` body carries `error.code` `invalid-retention` (a negative or non-integer window, a wrong type or an unknown field is `422`, malformed JSON `400`, a missing content type `415`). The unattributed Run is compacted like any ended Run; only the legacy Run is exempt. The calls file rolls at the first write after the UTC date changes and carries only this process's open calls. A panic in crash detection (the poll, a delayed restart, the provider-host refresh, or the reaper's own task) now reaches the diagnostic sink, not only the panic hook's line on stderr; one that leaves the engine unusable says so once, names the fix (restart the host), and stops crash detection. `ended_run_cutoff` takes the stored Run window in days (breaking within 0.12.0).

> **Shipped in v0.12.0 — the sweep leaves paused and held Runs alone (hekma-engine 0.12.0).** A Run under a hold or a breach latched under `pause`, on it or on a Run above it, is no longer marked silent or ended by the sweep, so a budget pause no longer expires on its own and hands the client a fresh budget. Holding a Run, or pausing an agent, now sets the Runs beneath it `held` (silent ones included), and a release frees them from a fresh idle window, renewing a Lease that lapsed while they waited.

> **Shipped in v0.12.0 — sweep settings and the `going-silent` Anomaly (hekma-engine 0.12.0).** `hekma run sweep` (and `GET`/`PATCH /v0/sweep`, Operator only) shows and changes the idle window (default 15 minutes), the silent window (default 60 minutes) and the scope: `wire` (default) or `wire-and-children`, which also sweeps child Runs opened with `hekma run open` that hold no Lease. A change applies at the next sweep tick, within 5 seconds; each window must be between the 5-second sweep interval and 30 days (`400 invalid-sweep`). A Run the sweep marks `silent` carries the new `going-silent` Anomaly and `silent_ends_at`, the time it ends unless it shows activity first, in `hekma ps` (a note line), `hekma run show` (ENDS), Run documents and the `status-changed` event; `hekma.run.anomalies` counts it, and a call, heartbeat or renewal clears it. `hekma ps`'s ANOMALIES column is at least 12 characters wide. The one upgrade note is the schema: `state.db` migrates one way to schema 30 (the stored settings). Engine surface within `hekma-engine` 0.12.0 (no version bump): `Anomaly::GoingSilent`; `silent_ends_at` on `RunEvent`, `RunView` and `RunSummary`; `Engine::lease_settings` and `set_lease_settings`, `LeaseSettings`, `LeaseSettingsChange`, `LeaseSettingsError`, `SweepScope`.

> **Shipped in v0.12.0 — CLI output and per-call record fixes (hekma-engine 0.12.0).** `hekma calls list` no longer cuts a call id, a run id or a start time in its table (it can be 160 columns wide, and its header reads `TOKENS in/out`), accepts any RFC 3339 offset in `--from` and `--to` (and `from`/`to` on `GET /v0/calls`, where it echoes them as UTC; the old parser took only `Z`, `z` or `±00:00`), and refuses a malformed `--token-id` with exit 2 and an instant past `9999-12-31T23:59:59Z` as `invalid-time`. `hekma ps` shows `held (3 calls, oldest 12s)` whole, `hekma run show`, `run open` and `run close` print `—` for the dollars of a Run no Rate prices, and `hekma proxy set --json` prints the same shape as `show --json`. Several messages that said custody, reroute or wire hold were not available yet, named a value the operator never typed, or ended in two full stops now say what is true.

> **Shipped in v0.12.0 — after a crash, the next host does what the dead one asked (hekma-engine 0.12.0).** Each Service Host records its Handoff Mode. After a crash the next host reconnects to the agents when that mode was on, and stops them when it was explicitly off, ending their Runs with cause `engine-crash`. With no mode chosen it adopts them as before. Detached starts are never stopped. A start that reconciled anything records one `recovery` event summing it up; `EngineEvent` gains `Recovery` (breaking within 0.12.0). `state.db` migrates one way to schema 29.

> **Shipped in v0.12.0 — Handoff Mode and in-place upgrades, a preview (hekma-engine 0.12.0).** `hekma serve --handoff` (or `HEKMA_HANDOFF=on`) releases agents running in their own Shim when the host stops, instead of stopping them; the next host reconnects to them. Agents held directly are still stopped. Off by default. `hekma serve --upgrade` moves a running host onto the newly installed binary in place, on Unix: agents in their own Shim keep running and the metering proxy refuses no connection; agents the host holds directly (every agent unless `HEKMA_SHIM=1`) are stopped. The started notice and `GET /v0/host` say whether the service manager would stop those agents with the host (a systemd, launchd or container check). `hekma self-update` now runs that upgrade for you after replacing the binary (`--no-restart` skips it).

> **Shipped in v0.12.0 — bypass detection, a preview (hekma-engine 0.12.0).** Each agent's Shim checks its process tree every 5 seconds for direct connections to a known provider host. On a Run with key custody on, a finding is the `bypass` Anomaly (`bypass[<host>]` in `hekma ps`, counted by `hekma.bypass.detected`); with custody off or no wire path it is an informational note. Every supervised Run shows its detection state (`active`, `unavailable` or `unreported`), so none reads as checked without a check. It never stops a Run. Linux and macOS. `state.db` migrates one way to schema 28.

> **Shipped in v0.12.0 — agents in their own Shim, a preview (hekma-engine 0.12.0).** With `HEKMA_SHIM=1` on `hekma serve` (or `EngineOptions::shim_exe` when embedding), each agent runs under its own small supervisor, so it keeps running when the host crashes or is killed, and the next host reconnects to it (a host that stops normally still stops it, unless Handoff Mode is on). It is off by default and Unix only; ACP agents are unaffected. `state.db` migrates one way to schema 27.

> **Shipped in v0.12.0 — reconciliation (hekma-engine 0.12.0).** `hekma run reconcile` (and `POST /v0/runs/{id}/reconciliation`) puts a Run's confirmed usage, from the provider's invoice or your gateway, beside Hekma's estimated figures. Nothing estimated is overwritten. `hekma run show` labels both figures and reports the drift, a retry with the same reference changes nothing (without `--ref` the CLI builds the reference from the figures, source and note), every submission is recorded as the Operator's, a compacted Run refuses a new reference with `run-compacted` while its stored submissions stay readable and a retry still replays, and budgets keep acting on estimates. `state.db` migrates one way to schema 26.

> **Shipped in v0.12.0 — retention and compaction (hekma-engine 0.12.0).** Ended Runs no longer pile up: past the Run retention window (seven days by default) an ended Run with no open descendant is reduced to its totals, labels, end cause and timestamps, and `hekma run show` answers that summary. Per-call records move to a new file each UTC day, and a file past the calls window (seven days) is deleted whole. The Service Host does both when it starts and then daily. Change either window with `hekma run retention --runs N --calls N` or `PUT /v0/retention` (1 to 3650 days); the Run window is also `hekma ps`'s window. Usage records, events and the export outbox are kept. Writes no longer slow down as Runs accumulate: a host stopped re-reading every open Run after each of its own commits. `state.db` migrates one way to schema 25.

> **Shipped in v0.12.0 — the Shim, part one (hekma-engine 0.12.0).** Internal groundwork, with no change to how agents run: a hidden `hekma shim` command and the engine's `shim` module add the small supervisor that will own each supervised process so that it outlives the engine. Nothing uses it yet; see the architecture page.

> **Shipped in v0.12.0 — `otlp-metrics v2` (hekma-engine 0.12.0).** The OTLP exporter now emits `otlp-metrics v2` by default: series group by Control Depth, the Policy that supplied a breached limit and the label keys you allow-list (`--otlp-label-keys`, none by default, capped per key by `--otlp-label-cardinality`), never by Run; Run ids ride exemplars. Wire and observed Runs export, and four families are new (`hekma.run.anomalies`, `hekma.calls.unscented`, `hekma.telemetry.received`, `hekma.otlp.folded`). `https://` collectors work, with `--otlp-ca-file` for your own root. Every sum and histogram, in v1 and v2, now says `aggregationTemporality: 2` (cumulative); earlier builds of main wrote `1`, which OTLP defines as delta, on sums and nothing on histograms (no release shipped an exporter). **Deprecation:** `otlp-metrics v1` stays available with `--otlp-exposition v1` for at least one minor release, and is removed only in a major release; see the migration notes on the telemetry page.

> **Shipped in v0.12.0 — fixes to the metering proxy beyond loopback (hekma-engine 0.12.0).** `--metering-listen [::1]:4693` now names `http://[::1]:4693` everywhere the proxy's address appears (the started notice, `control.json`, `GET /v0/proxy`, `hekma binding show`, `hekma proxy show` and `proxy set --json`, and a supervised agent's base URL); it used to say `127.0.0.1`, which that bind refuses. **Behaviour change:** beyond loopback only `0.0.0.0` and `[::]` are accepted, because supervised agents reach the one listener on `127.0.0.1`; a single interface's address is refused at start (exit `2`) where it used to start and refuse the agents. A wildcard whose `127.0.0.1` does not reach the proxy (`[::]` where it takes only IPv6, or another process holding `127.0.0.1:<port>`) does not start the proxy: like a taken port, the host keeps running, says why and refuses `engine-observed` starts. Without `--proxy-public-host`, the started notice says it has no address to show instead of printing `https://0.0.0.0:<port>`, and `GET /v0/proxy`, `control.json` and `hekma binding show` leave the remote address out. A taken port names the address that was asked for. The port-squatting note no longer suggests socket activation, which Hekma does not support. `401 hekma_credential_revoked` says whether it was a Run Key or a proxy-access credential, and `401 hekma_unknown_credential` now names both classes in its message. `--proxy-public-host` takes a bare name or IP address and refuses a scheme, port, path or IPv6 zone (exit `2`). A TLS key Hekma cannot use is named as such and no longer blamed on the certificate; an EC key written with explicit curve parameters (macOS's LibreSSL `openssl`) is refused with its remedy. Engine surface (breaking within 0.12.0): `ProxyStartError::Bind` carries the `addr` it tried (not a `port`) and its `kind`, and `ProxyStartError` gains `BindMissesLoopback`, `Ipv6OnlyWildcard` and `LoopbackHeldElsewhere`.

> **Shipped in v0.12.0 — the metering proxy beyond loopback (hekma-engine 0.12.0).** `hekma serve --metering-listen 0.0.0.0:8400 --proxy-tls-cert … --proxy-tls-key …` lets clients on other machines use the metering proxy, over TLS. Every call from another machine carries a credential: the endpoint binding's proxy-access credential as its API key (it never reaches the provider; the binding's custodied key does), or a Run Key of a Run Hekma did not start. Without one, `401 hekma_authentication_required`; on another binding, `403 hekma_credential_out_of_scope`. Supervised agents keep their loopback address unchanged. **Behaviour change:** TLS certificate and key files, the Control API's included, must now be readable only by their owner. The started notice warns when other users could take the proxy's port while Hekma is stopped.

> **Shipped in v0.12.0 — the identity-header switch and Hekma in front of a gateway (hekma-engine 0.12.0).** `hekma proxy set identity-headers off` (or `PATCH /v0/proxy`) stops the metering proxy adding `x-hekma-run-id` and `x-hekma-labels` to forwarded calls. The setting is stored, so an auto-started host follows it, and it applies to the next call with no restart. `hekma binding set <name> --identity-headers on|off|inherit` sets one binding's own, and `hekma serve --identity-headers` or `--no-identity-headers` overrides it for one run. The headers, what they carry and the default (on) are unchanged. A new page, *Hekma in front of a gateway*, has two example recipes for LiteLLM, Portkey or a similar gateway. `state.db` migrates one way to schema 23. Breaking engine surface within 0.12.0: `MeteringProxyOptions.identity_headers` becomes `Option<bool>`, and `EngineEvent` gains `ProxySetting`.

> **Shipped in v0.12.0 — hold, release, reroute and reject (hekma-engine 0.12.0).** `hekma hold`, `release`, `reroute` and `reject` (and their Control API routes) act on a Run's model calls at the metering proxy, one Run or a Selector at a time. Held calls wait in arrival order and are checked again when released; a rerouted call goes to a binding route's upstream; a rejected one gets the new `402 hekma_run_reject`. A latched `pause` now holds a wire Run's calls and a latched `stop` refuses them. `pause`, `resume`, `stop` and `drain` on a Run that owns no process and has a wire path act on its calls; `resume` or `release` on a child held only because an ancestor is held or paused is refused (`409 verb-unavailable`, naming that ancestor), and releases once nothing above holds it. `hekma ps` shows a held Run's parked calls. New rows: `hekma_run_reject`, `hekma_hold_full`, `hekma_hold_interrupted`. `state.db` migrates to schema 22, one way. See docs/metering-proxy.md.

> **Shipped in v0.12.0 — inbound OTLP (hekma-engine 0.12.0).** A client that only exports OpenTelemetry can become a Run: `POST /v1/metrics` on the Control API takes OTLP/HTTP+JSON under a binding's announce credential, reads `hekma.run.external_id`, `hekma.label.*` and cumulative `gen_ai.client.token_usage` (a histogram's `sum`, or a sum's value; delta series are skipped), and creates or renews an `observed` Run — with a Lease and never a Run Key. Only the increase in each cumulative count is recorded, as `telemetry-reported` usage, always estimated, so a retried batch never counts twice. It counts toward budgets, where `warn` executes and `block`, `pause` and `stop` act as `warn`. A Run metered by the proxy keeps per-call metering; its telemetry is skipped. Protobuf and gRPC go through a Collector (`415` otherwise). `state.db` migrates to schema 21, one way. Governance vectors gain three cases (79). See docs/telemetry.md.

> **Shipped in v0.12.0 — announce and Leases (hekma-engine 0.12.0).** A client Hekma did not start can announce itself: `x-hekma-announce: <id>` on a call through the metering proxy, or `POST /v0/runs/announce` under its binding's announce credential. The identity gets one Run, shared with any `x-hekma-run` split of the same id, and the announce that creates it returns its Run Key and refresh credential once (the endpoint's `201`, or the call's new `x-hekma-run-key` and `x-hekma-refresh` response headers); announcing it again renews it and issues nothing. Announced Runs hold a 60-second Lease, renewed by their calls and by `POST /v0/runs/{id}/heartbeat`. Runs that go quiet are marked `silent` (a lapsed Lease, or 15 minutes without traffic for a wire Run with no Lease), never stopped, and end with cause `silent-window` after 60 minutes silent, their keys revoked; a binding's Run and the unattributed Run included. Supervised Runs are never swept, and neither are child Runs opened with `hekma run open` unless the sweep scope is widened. An announcing call is served under every Scent-Check Mode. Callers add no Run to a subtree that already holds 1,000 open Runs. `state.db` migrates to schema 20, one way; every open Run's idle window starts at the upgrade. See docs/announce.md.

> **Shipped in v0.12.0 — Scent-Check Modes act at the metering proxy (hekma-engine 0.12.0).** Policies now take `--scent-check shadow` or `enforce`. A call that no valid Run Key identifies is served under `off`; served and marked with the Run's new `unscented` Anomaly under `shadow`; refused with `401 hekma_unscented_call` under `enforce` — under the strictest mode of the Run and every Run above it. A Run's own Caller may tighten its mode through the limits route, never lower it; a mode alone is a complete change. The default is `off` everywhere, and nothing changes at upgrade. **Breaking within 0.12.0:** `scent-unavailable` and `RunError::ScentUnavailable` are removed. Governance vectors stay 1.4.0 with three new cases (76).

> **Shipped in v0.12.0 — key custody, a preview (hekma-engine 0.12.0).** Set `provider.api_key = "secret:NAME"` and Hekma holds the agent's provider key: the agent's API-key variable gets its Run Key, and the metering proxy swaps in the real key, only for a Run Key Hekma issued, only over `https` to the origin and paths pinned for the key, and masks it in responses. It is a **preview, not yet supported** until the pending security rulings are recorded and its tests pass in CI; see the threat model on the Run Keys page. **Breaking:** an `engine-observed` agent whose provider key Hekma does not hold is now refused at start (set `provider.api_key`, with `provider.custody = "off"` for an `http` gateway, or switch the adapter to self-reported). A start that custody refuses answers `409 custody-refused`. Also new: the proxy's Host/Origin guard (`403 hekma_bad_host`, `--proxy-allowed-hosts`, `--proxy-allowed-origins`), `400 hekma_path_not_allowed`, `provider.isolate_home`, a recorded `secret_revealed` event before a custodied `--reveal`, a non-dumpable host on Linux, and custody in `hekma ps`, `hekma run show` and Run documents. `state.db` migrates one way to schema 19. Breaking engine surface within 0.12.0: `EngineError` gains `Custody`, `EngineEvent` gains `SecretRevealed`.

> **Shipped in v0.12.0 — per-call records for Hosts: `hekma calls` and `/v0/calls` (hekma-engine 0.12.0).** `hekma calls list` and `GET /v0/calls` page the metering proxy's per-call records newest first, filtered by Run, Run Key token id, outcome, disposition, status class, model, Control Depth, binding and a start-time window, with a `problems` view for every call that did not pass cleanly; `hekma calls show` and `GET /v0/calls/{call_id}` read one. Operator only. A record carries ids, depth, binding, disposition, outcome, status, model, token counts (`null` when unknown) and timings, never a prompt, response, header, key or upstream address. Pages hold at most 1,000 records, a scan budget bounds sparse filters (the page says `scan_limited`), and unreadable or newer calls files are skipped and counted. The calls store moves to schema 2 (two indexes). The perf harness gains `--calls-seed <N>` (p99 < 1 s). Additive engine surface within 0.12.0: `Engine::list_calls`, `Engine::call` and the calls types.

> **Shipped in v0.12.0 — one shared metering proxy, endpoint bindings and `proxy-wire v1` (hekma-engine 0.12.0).** One loopback metering proxy per state directory, on a port that stays the same across restarts (`--metering-listen` to pin it), replaces every per-agent metering listener. A supervised agent's injected base URL becomes `<proxy url>/_hekma/runs/<run id>`; manifests do not change. Any other client reaches the proxy through an **endpoint binding** (`hekma binding create openai --prefix /openai --upstream https://api.openai.com/v1`, or `/v0/bindings`), and calls nothing claims land on a listed, budgetable **unattributed** Run. `block` now works for every Run with a wire path. **Outbound identity headers are on by default:** forwarded calls carry `x-hekma-run-id` and `x-hekma-labels` to your model provider; `hekma serve --no-identity-headers` turns them off. Every proxy response is typed `proxy-wire v1` JSON (docs/metering-proxy.md). `state.db` migrates one way to schema 18. Governance vectors stay 1.4.0 with four new cases (73).

> **Shipped in v0.12.0 — Run Keys: each Run's own credential (hekma-engine 0.12.0).** Every supervised launch gets its own Run Key in `HEKMA_RUN_KEY` (32 bytes from the OS random source, no fallback; revoked when its process exits, so each Restart Policy relaunch has a fresh key), and `POST /v0/runs` returns a child Run's Run Key and refresh credential once. A Run Key acts as its Run's Caller: it opens child Runs beneath its Run (at most 1000 open per parent), closes them and tightens their limits, and nothing else (`403 run-out-of-scope`/`forbidden`); a supervised agent's key is loopback-only. `POST /v0/runs/refresh` trades a refresh credential once, and reusing one revokes the current pair of its own launch and raises the `credential-reuse` Anomaly. `hekma run revoke-keys [--no-cascade]` revokes a Run's keys and, by default, every key issued under them, refused from the next request and durable across a hard kill; `hekma run keys` lists token ids read-only; `hekma run open --print-key` prints a pair once (without it none is issued). Credentials are stored as SHA-256 hashes and shown once; one in a Control API URL is refused (`400 credential-in-url`) and revoked; the metering proxy refuses one with a typed `proxy-wire v1` error but does not revoke it, since anyone on loopback could have sent it, and strips `x-hekma-run-key` before forwarding. The reserved `run.key`/`run.refresh_key` keys accept `env` targets only and cannot be set. A new `credential` event kind; `limits-changed` gains `limits_layer`; Caller limits fixes (an effective Caller action over a depth-fallen-back Policy action, the `unpriced-model` Anomaly kept, a dormant Caller row clearable, no Caller `block` in place of `pause` or `stop`, an Operator clear lifting a Caller row). Governance vectors stay 1.4.0 with six Caller-layer cases appended. `state.db` migrates one-way to schema 17. Breaking engine surface within 0.12.0: `EngineEvent` gains `Credential`, `Anomaly` gains `CredentialReuse`, `RunError` and `EngineError` gain credential variants, `ChildRunRequest` gains `issue_credentials`, `RunEvent` gains `limits_layer`.

> **Shipped in v0.12.0 — Selectors on the lifecycle verbs and `hekma budget` (hekma-engine 0.12.0).** `hekma agent stop|pause|resume|drain` and `hekma run close` take an agent, a run id or `--selector`, with `--dry-run`, `--yes` and `--json`: on the Run that owns an agent's process the verb is the agent's own; a child Run with a wire path has its calls held, released or rejected (and, for `stop` and `drain`, the Run ended) at the metering proxy, and one with no wire path is refused per Run, naming why; a set of several Runs is confirmed on a terminal only; and every verb prints one shared per-Run results document with the first failure's exit class. `hekma budget show|set` reads and writes limits on a Run (`show` with a Selector or no target lists Runs as `hekma ps --all` does, paged): a Run-level limit outranks the agent's configuration and every Policy, and belongs to the Run — it ends with it, and a new start opens a Run without it; every result says so, pointing at `budget.*` configuration or a Policy for limits every future Run should carry. A ceiling raised above the totals now re-arms and lifts the matching `block` fence reason on a live Run from every path (`hekma budget`, a configuration write, a Policy change), reason by reason; one lowered to or below the totals breaches at once. The Control API gains `POST /v0/runs/select` (the matched Runs as listing rows and a single-use, credential-bound, 10-minute set token carried in the body of the new set routes `POST /v0/runs/stop|pause|resume|drain|close`, `PATCH /v0/runs/labels`, `POST /v0/runs/limits`), per-Run lifecycle routes and `GET`/`PATCH /v0/runs/{id}/limits`; `hekma label --selector` acts through one set call, and its `--dry-run` refusals print on stdout as `Run <id> would refuse (<code>): <reason>` like every set-taking verb (they were `Run <id> not labeled: …` on stderr). A new `limits-changed` Run event (additive). Governance vectors move to 1.4.0 with a `rearm` case kind (a consumer pinned to 1.3.0 keeps its verdicts). No `state.db` step. Breaking engine surface within 0.12.0: `RunEventKind` gains `LimitsChanged`, `RunError` gains `ScopeUnavailable`, `RaiseForbidden` and `VerbUnavailable`, `Case` gains `Rearm`, `CoverTag` gains `ReArm`, `LimitSource` gains `Caller`, and `RunLimits` and `RunEvent` gain fields.

> **Shipped in v0.12.0 — `hekma ps`: the Runs that need you, newest first (hekma-engine 0.12.0).** `hekma ps` lists the Runs that need attention — an Anomaly (an ended Run only within seven days of its end) or a `held`, `silent` or `stale` status — newest first, counting healthy open Runs in the footer; `--all` lists everything inside the window and `--cursor`/`--limit` page without duplicates, `--selector` filters by bound or caller label and pages past the verb cap. Each row carries the Control Depth, Status, Anomalies with each latched Breach Action (`breach[block]`), labels, subtree usage and headroom against the resolved limits (the Policy named, the cumulative scope on process-owning rows, dollars only where a Rate prices them); `--json` carries every figure whole, the latches, each limit's source, the effective Breach Action and the kept-on-pause marker. `GET /v0/runs` serves the same document with typed 400s; `/v0/events` frames gain `id: <seq>`, a `?selector=` filter over the subject Run's current labels, and `Last-Event-ID` resume with typed 409s below the floor or past the tail. `state.db` migrates one-way to schema 16 (three partial listing indexes). The perf harness gains `--ps-seed <N>` with a strict first-page p99 gate. Breaking engine surface within 0.12.0: `RunError` gains `InvalidCursor`; additive: `Engine::list_runs`, `subscribe_sequenced`, the listing types, the cursor codec and `Engine::event_subject_labels`.

> **Shipped in v0.12.0 — Policies and the `warn` default (hekma-engine 0.12.0).** The default Breach Action is now `warn`: a breach with no Breach Action configured is recorded, raises the Run's `breach` Anomaly and is published, and acts on nothing. Agents that relied on the old implicit `pause` keep it: the first open of the upgraded state directory writes `pause` into their configuration, records one `breach_default_upgraded` event and shows a "kept on pause by upgrade" note; a malformed `breach_action` fails closed to `pause`. `hekma policy list|show|create|change|delete` and `/v0/policies` (Operator bearer) set Token Budgets, Cost Caps, a flat Rate and a Breach Action for every Run a Selector matches by bound label; each limit resolves on its own (a malformed `breach_action` fails closed to `pause` first, then explicit limits, then the most specific Selector with ties to the tightest value, then the stored, editable `default` Policy, whose model-keyed Rate table starts empty — a flat Rate on it is refused). A named Policy arms a child Run's own level when its bound labels match, and every Run resolves at creation, at every depth change and at every label change. A change applies at once: a lowered ceiling breaches, a raised, cleared or deleted one re-arms and lifts the matching `block` fence (cumulative ceilings compare against the agent's lifetime totals), and a Selector change re-resolves the Runs both Selectors match. A Breach Action a Run's depth cannot execute acts as `warn` with the `depth-fallback` Anomaly; a Policy Cost Cap with no Rate raises `unpriced-model`. New `policy` and `breach_default_upgraded` event kinds. The governance conformance vectors move to 1.3.0 with a `policy` case kind (a consumer pinned to 1.2.0 keeps its verdicts). The agents-in-CI recipe and dogfood lane set `stop` explicitly — a spend cap in CI ends the job. `state.db` migrates one-way to schema 15. Breaking engine surface within 0.12.0: `EngineEvent` gains `Policy` and `BreachDefaultUpgraded`, `Anomaly` gains `UnpricedModel`, `RunError` gains `PolicyNotFound`, `PolicyExists`, `PolicyDefault` and `ScentUnavailable`, and `FleetEntry` gains `breach_default_upgraded` (additive).

> **Shipped in v0.12.0 — bound labels: `hekma label` (hekma-engine 0.12.0).** `hekma label set|remove` binds and unbinds labels on a Run, an agent's open Run, or every open Run a `--selector key=value[,…]` matches, with confirmation for several matches (`--yes`; refused without a terminal), `--dry-run`, per-Run results and `--json`; the exit code is the first failure's. A label set this way (origin `label-verb`) outranks the agent's `labels.<key>` configuration (origin `config`) and caller labels, survives configuration writes, relaunches and adoption, and its removal restores the configured value. Removing a configured or caller label, or changing an ended Run, is refused with a stable code; a Caller can never set a bound key. The Control API gains `GET`/`PATCH /v0/runs/{id}/labels` (Operator bearer). `labels-changed` Run events gain `prior_labels` and a cause, and bound labels gain `origin` (additive). `state.db` migrates one-way to schema 14. New engine surface within 0.12.0: `Engine::label_run`, `select_runs`, `instance_run`, `LabelChange`, `LabelOutcome`, `LabelOrigin`, `Selector`; `Label` gains `origin`, `RunEvent` gains `prior_labels`, `RunError` gains five variants.

> **Shipped in v0.12.0 — Runs as first-class entities (hekma-engine 0.12.0).** A Restart Policy relaunch now continues the same Run, so **per-run budgets no longer reset when a crashed agent is relaunched**: the run id, the per-run totals, recorded breaches (a fired `pause` or `stop` is applied again) and a per-run `block` fence carry across the crash; only `start` opens a new Run. Every supervised start is a Run with a ULID run id, a Control Depth, a Run Status that follows the lifecycle, and the `failed` and `breach` Anomalies. Hosts open child Runs with `hekma run open`/`close`/`show`, `/v0/runs` on the Control API, or `Engine::open_child_run`: a child's usage counts on every ancestor and every ancestor's ceilings apply (its own ceilings take `warn`). `labels.<key>` config binds labels on an agent's Runs. The bus, SSE and export carry a new `run` event kind. Governance vectors move to 1.2.0 (additive: the `ancestor-ceilings` rule and the `chain` case kind). `state.db` migrates one-way to schema 13. `hekma-engine` 0.12.0 is a breaking surface change: `EngineEvent` gains `Run`, `Case` gains `Chain`, `CoverTag` gains `AncestorCeilings`. On crates.io it is one hop, 0.7.0 → 0.12.0: the 0.8.0–0.11.0 bumps named below were in-tree version reservations only, never published, and everything they announced ships in 0.12.0.

> **Shipped in v0.12.0 — one store writer and Run-scale storage (hekma-engine 0.12.0).** Every `state.db` write runs on one store writer thread per engine process, and a usage event, its rollups, the budget evaluation, the breaches it fires and their export entries commit in one transaction (a transition likewise). A write waits at most 1 s, then fails with `Busy` and is not applied. On a breach the bus and export now show usage, then every breach, then the `pause`/`stop` transition. Changing the Breach Action mid-Run fires a recorded breach once more under the new action. Transitions, breaches and the export outbox move into `state.db` (`instance.log` and `breaches.log` stay as mirrors; the outbox files are imported once and renamed `*.migrated`), export seqs become global across engine processes, and adopted observed instances no longer lose usage to a restarted sequence. The upgrade is one-way: an older engine refuses the migrated state dir, and one already running should be stopped before upgrading. `hekma-engine` 0.12.0 (the in-tree 0.11.0 step); no public types change.

> **Shipped in v0.12.0 — the wire fence: a `block` Breach Action (hekma-engine 0.12.0).** `budget.breach_action = block` (never a default) makes the engine-observed metering listener refuse every further model call once a budget or Cost Cap is breached, while the agent keeps running; the breach event records `"action": "block"`. The refusal is the first slice of `proxy-wire v1`: HTTP `402`, `x-should-retry: false`, and a JSON body (`error.type` `hekma_budget_block`, `error.code` naming dimension and scope) that OpenAI and Anthropic SDKs parse and do not retry. The fence lifts with the Run, is raised before a new Run's first call when it starts at or over a `block` ceiling, and is rebuilt on engine restart and adoption. `block` is refused at `config set` on an instance without the listener. It is cooperative: an agent that calls its provider directly is not fenced. Governance vectors move to 1.1.0 (additive: the `block-fence` rule and the `fence` case kind). `hekma-engine` 0.12.0 (the in-tree 0.10.0 step) is a breaking surface change: `BreachAction` gains `Block`.

> **Shipped in v0.12.0 — the agents-in-CI recipe (docs + dogfood lane).** A recipe page (docs/agents-in-ci.md) ships the whole copy-paste path: a tag-pinned checksum-verified binary download, agent registration with a token budget and Breach Action, two-clock bounding (`timeout-minutes` + Hekma's bounded commands), a `$GITHUB_STEP_SUMMARY` renderer over `--json` (micro-dollars with their `estimate_label`, honest `—` where no rate or cached subset exists), exit-code branching with the no-breach-code honesty (a breach is proven from the Fleet row, spend from usage totals), and `secret:NAME` wiring for auth-gated agents. A new `agents-in-ci` CI job dogfoods the recipe on every PR with two deterministic legs against the bundled fake agent — a success leg that asserts the committed batch, the budget block, and the exact derived dollars (1650 µ$ estimated), and a breach leg that proves the 90-token pause from the public surface and asserts the honest absence of dollar fields when no rate is configured.

> **Shipped in v0.12.0 — the adapter gallery (docs surface).** A curated, CI-validated index of the agents that run under Hekma ships under `docs/adapters/`: ten entries — Copilot CLI, Hermes, opencode, Claude Code, Codex, Gemini CLI, goose, Crush, Aider, Cursor CLI — each with a per-capability honesty table in the Capability Declaration vocabulary, an explicit evidence class (`run-verified` / `contract-validated` / `characterized`), and the re-validation duty. The Aider entry ships the gallery's first `adapter.toml`, validated on every push by the conformance kit against a PATH-shadowed bundled fake (CI never launches real agents); drift guards fail the build when a manifest, its page, or any of the three nav surfaces diverge. The README and the docs site link the gallery; the deployed-site port lands with the next ktesio.dev sync (the docs probe pins the gallery URL until then).

> **Shipped in v0.12.0 — opt-in OTLP telemetry export (the `otlp-metrics v1` exposition).** `hekma serve` (and the `hekma-host` container binary) gains three flags — `--otlp-endpoint <url>`, `--otlp-headers <k=v,...>`, `--otlp-flush-interval <secs>` (default 10) — that turn on a host-owned metrics exporter: it subscribes read-only to the engine's committed-event stream and POSTs OTLP/HTTP+JSON metric batches to `<endpoint>/v1/metrics` on a bounded cadence. The privacy default is structural: with no endpoint configured the exporter does not exist — no task, no dial, nothing leaves the machine (test-proven). The exposition is versioned and documented in docs/telemetry.md: `gen_ai.client.token_usage` (histogram, `gen_ai.token.type` input/output/cached, fixed documented bounds; `gen_ai.client.operation_duration` is absent — no producer, never fabricated), `hekma.budget.breaches` (sum, dimension/scope/action attributes), `hekma.usage.cost` (cumulative USD sum from integer micro-dollars, MANDATORY `estimate_state` attribute — a reconciled figure is a new series, never a replacement; no code path exports an unlabeled dollar), `hekma.agent.state` (gauge by state), and `hekma.otlp.dropped` (the always-emitted self-metric for bus lag, queue overflow, and dropped batches — every loss is also a `[hekma] ` stderr diagnostic). Wire rules follow the opentelemetry-proto JSON mapping (camelCase, decimal-string 64-bit ints, numeric `aggregationTemporality`); resource attributes carry `service.name=hekma-host`, the version, and a state-dir-derived instance id. Delivery degrades visibly and never blocks supervision: bounded POST timeouts, bounded retries for 429/503/504 and timeouts only, drop-oldest under a collector outage, and a bounded final flush at shutdown whose undelivered in-flight points are named (cumulative sums reset at restart — the documented restart-reset; the outbox remains the only durable export surface). the collector may be `http://` or `https://` (`--otlp-ca-file` adds a root to trust; see the `otlp-metrics v2` entry); header values may be `secret:NAME` references resolved at startup (unresolvable = a typed startup refusal; values live behind a redacting type and never enter a log). Two honest v1 limitations: `hekma.usage.cost` data points come only from cumulative-scope dollar breaches (an instance that never breaches exports no cost series; per-usage-event cost needs a named engine payload extension), and the exporter observes only its own lifetime (adoption-time events before exporter start and the shutdown-drain window are not exported — by design; the ledger stays lossless). **No engine API changes, no new event kinds, no new dependencies** — the host's dependency tree is unchanged; the exporter is unpublished-crate surface (`hekma-host`, `publish = false`).

> **Shipped in v0.12.0 — the service-mode gateway reference manifest and the four TCK sections (conformance kit + docs).** The conformance kit gains THE reference gateway manifest — the one `adapter.toml` declaring all five epic-18 service-mode declarations (readiness http-get on the models endpoint, heartbeat liveness, `[exit_codes] restart_requested = [75]`, the cooperative pause/resume pair, `[drain]` with an idle marker) plus the config/memory delivery pairs and the `--dump` seam, composed from ONE start command — and the TCK grows from eight to twelve sections (`drain`, `readiness`, `liveness`, `exit_classes`; drain deliberately before pause so the drain's pause sentinel anchors the idle signal). Each new section consults the subject's declaration: declared → proven end-to-end (failing legs on twins — a subject is never deliberately broken or exited); undeclared → `not_applicable` naming the absence; unreadable → a named failure, never a fabricated "declares nothing". The kit's end-to-end run drives the reference gateway through every applicable section — the epic's integration proof — and `docs/manifest.md`'s Complete Example shows the same shape. The deprecation surfaces record that the hermes kind's **service-mode successor has landed** (a gateway-shaped agent registers as a manifest adapter); the `hermes` kind keeps working unchanged, removal stays at a future MAJOR. **No version bumps, no engine behavior changes** — Adapter Contract 1.1.0, adapter-api 0.3.0, engine at its in-tree 0.9.0 (it ships as 0.12.0), report `schema_version` 1 (consumers pinning the section list need the new count and order).

> **Shipped in v0.12.0 — cooperative pause commands and the drain verb.** The manifest gains the optional `[lifecycle.pause]`/`[lifecycle.resume]` command pair (Adapter Contract stays **1.1.0**, additive same-major; `hekma-adapter-api` rides **0.3.0** — the pair rule refuses a half-pair at registration naming both fields) and the optional `[drain]` section (`timeout_ms` `1..=600000` required, an optional Agent-Home-relative `idle_file`; a contract-1.0.0 engine rejects it at parse time). When the pair is declared, `pause`/`resume` RUN THE COMMANDS instead of the OS signal path — the agent suspends itself under its own program, OS-independent, even where the capability table says `unsupported` — and the stop of a cooperatively-paused instance skips the OS resume signal with a visible note. A failing or overrunning command (the 30 s standalone cap) rejects the verb with the state untouched. The NEW `hekma agent drain <name> [--timeout-ms <ms>]` verb composes pause → bounded idle wait → stop: the bound is three-tier (`--timeout-ms` > `[drain].timeout_ms` > the 30 s default), BOTH outcomes are command successes (exit 0) — a timed-out drain STILL stops the instance, reported as `completed: false` with the measured `waited_ms` on the terminal cause and a stderr note — a manifest with nothing declared to wait for drains directly with a zero-wait diagnostic, and non-`running` rows refuse the drain (exit 4). `hekma-engine` stays at its in-tree **0.9.0** (it ships as 0.12.0), but the public `TransitionCause` enum gains `PauseCooperative { command }` / `ResumeCooperative { command }` / `DrainStopped { completed, waited_ms }` and `EngineError` gains `PauseCommandFailed` / `DrainRefused` / `DrainBoundInvalid` — **hosts matching either exhaustively need the new arms** — `EngineOptions` gains one `#[doc(hidden)]` field (`pause_command_cap_override` — exhaustive constructors need it), and the new `Engine::drain`/`Blocking::drain` return `DrainReport { instance, outcome }`. **Reader break, beyond the compile-time arms**: the `pause-cooperative`, `resume-cooperative`, and `drain-stopped` serde tags are new on the wire — an older binary deserializing a newer engine's event stream containing such a transition fails with an unknown-variant error. The Control API gains `POST /v0/instances/{name}/drain` (both outcomes `200`, the `DrainDocument` reporting the outcome honestly).

> **Shipped in v0.12.0 — declared exit-code classes and the stable-window reset.** The optional `[exit_codes]` manifest section (Adapter Contract stays 1.1.0 — a third additive section in the same minor; `hekma-adapter-api` rides **0.3.0**) gives the agent's OWN exit codes declared meaning: `restart_requested = [75]` takes the ordinary crash-path dance (`running → failed` + a restart plan on the standard backoff) under the NEW `restart-requested` cause naming the declared class, but the consecutive-failure counter is **NOT charged** — a restart-requested loop NEVER trips the crash-loop terminal (the operator declared the code a relaunch ask) while the backoff still grows with the recycle streak to its 60 s cap; under `Restart Policy: never` the operator's policy outranks the adapter's ask (terminal `failed`, no restart). `clean = [0]` lands `stopped` under the NEW `clean-exit` cause — settled exactly like a requested stop, no restart, no counter action (the next fresh start is the counter reset, as always). The classes classify RUNS, not launches: an exit during `starting` is a launch failure and is never classified, and a signal exit carries no code to classify. Alongside, the engine-owned **stable-window reset**: a crash after ≥ 30 s of continuously-`running` time resets the counter FIRST, so the crash charges as failure #1 (the reset is named in the cause's detail); a pause interval never counts (the anchor restamps at every resume), an adopted instance's anchor starts at ADOPTION (pre-adoption time is unobservable), and the 30 s window is supervision policy, deliberately not a manifest knob. No-section manifests stay byte-identical (pinned); a contract-1.0.0 engine rejects the section at parse time, naming it. Hosts matching the public `TransitionCause` enum exhaustively need the new `RestartRequested { code, detail }` and `CleanExit { code }` arms — and hosts that READ engine event data across versions need them too: the `restart-requested` and `clean-exit` serde tags are new on the wire, so an older binary deserializing a newer engine's event stream (or `--json` output) containing such a transition fails with an unknown-variant error.

> **Shipped in v0.12.0 — readiness probes and declared liveness: the adapter-declared gate on `starting → running` and the unresponsive failure.** The optional `[readiness]` manifest section (Adapter Contract 1.0.0 → 1.1.0, additive same-major; `hekma-adapter-api` → **0.3.0**, and `hekma-adapters-hermes` → **0.3.0** with it, since its adapter implements the 0.3 trait) declares ONE probe — `http-get` (http:// URL + expected status, targeting a literal loopback address — `127.0.0.0/8` or `[::1]` — no hostnames), `file-fresh` (Agent-Home-relative file + maximum modification age), or `log-contains` (a substring in this Run's captured agent output) — with its own `timeout_ms` budget. `agent start` waits for the probe on the engine's own poll cadence (surfaced on stderr, bounded, `--detach` included) and commits `running` only once it passes; a probe that never passes lands `failed` with the `readiness-timeout` cause naming the probe + the honest wait — terminal, never auto-restarted — while an exit during the wait follows the ordinary crash path verbatim (Restart Policy consulted, the restart runs on the engine cadence). No-section manifests keep a byte-identical start sequence (pinned); a contract-1.0.0 engine rejects the section at parse time, naming it. Joining it in the same release, the optional `[liveness]` section declares ONE runtime check — `heartbeat_file` (an Agent-Home-relative file the agent rewrites to prove it is alive; a missing file is failing, absent ≡ stale) or `http_get` (the same loopback-literal URL family + the one expected status) — each carrying `max_age_ms` (`250..=600000`): the declared signal failing **continuously** for the window fails the instance (`running → failed`, cause `unresponsive`, naming the check + the failing streak via `show`'s existing failed-cause projection, which now also renders the cause's optional verdict `detail` — e.g. a heartbeat file that was ALREADY ~N ms stale when the window first observed it — honesty that rides the cause everywhere it goes, not only the diagnostic), a blip that recovers inside the window never fails (one first-failure and one recovery diagnostic per cycle — three cycles, then ONE suppression note; never per-tick spam), a paused instance is never probed, the window re-derives fresh on restart, adoption, and resume-after-pause, and the Restart Policy applies verbatim (restart backoff, five consecutive unresponsive failures → the ordinary crash-loop terminal). Hosts matching the public `TransitionCause` enum exhaustively need the new `ReadinessTimeout { probe, waited_ms }` AND `Unresponsive { check, failing_for_ms }` arms — and hosts that READ engine event data across versions need them too: the `readiness-timeout` and `unresponsive` serde tags are new on the wire, so an older binary deserializing a newer engine's event stream (or `--json` output) containing such a transition fails with an unknown-variant error. The conformance report's `contract_version` field now carries `"1.1.0"` (it mirrors `CONTRACT_VERSION`) — harnesses pinning the literal `"1.0.0"` must update it.

> **Shipped in v0.12.0 — governance conformance vectors: the portable decision artifact.** A versioned, SHA-256-checksummed JSON document (`crates/hekma-engine/governance/vectors-v1.json` + `.sha256`; 26 cases, all 8 rules covered) generated from and verified against the engine's own budget/cost decision code, so a Host enforcing money at its own choke point can prove its guard matches — re-run every case, byte-exact, fail on any difference. New pure engine API (`governance::decide` + types — now the ONE decision implementation `enforce_budget` routes through; zero behavior change, the pre-existing battery passes unchanged), the new `hekma agent governance-vectors [--json]` verb (a summary, or the canonical bytes verbatim for `| sha256sum`), release assets + a CI verification job, and `docs/governance.md` with the pinning flow and the versioning policy (additive = minor; expected-output/schema change = major, announced). `hekma-engine` → **0.12.0** (this in-tree 0.9.0 step was additive; 0.12.0 as a whole is breaking).

> **Shipped in v0.12.0 — the host-mode service surface (hekma-engine 0.12.0).** `SpawnSpec` gains `inherit_env` (exhaustive constructors need it; `false` = clear-then-apply-only-declared — the Host's minimal-child-environment seam, story 17-2) and `RegistryError` gains the `ServeOptionsOpenTimeOnly` arm (exhaustive matches need it; the typed open-time-only guard, unreachable through the shipped open paths). `hekma-engine` → **0.12.0** — v0.11.0 published 0.7.0, so the host-mode surface took the next in-tree slot (0.8.0); crates.io sees it in the one-hop 0.7.0 → 0.12.0 release.

> **Shipped in v0.12.0 — transition-append compensation (durable-state honesty).** A transition whose durable event append fails after the store commit now compensates the row back to the prior state (the registry never disagrees with the last durably-landed event); the surfaced `Log` error names the compensation, or names both failures when the compensating write also fails (row honestly stuck at the new state — no retry loop, no fabricated event). Success path byte-identical; error detail text only, no API change.

> **Shipped in v0.12.0 — between-commands raw-log backlog: bounded follow prime.** `logs --follow`'s raw fallback cursor primes at the last N complete raw lines (default 200, `HEKMA_LOGS_BACKLOG_LINES`) instead of the file's end, so between-commands output streams at follow start under the same un-attributed qualifier; a gap beyond the window names its skipped count, a partial trailing line is never primed, and the live-capture guard keeps fresh attributed captures untouched (#298).

> **Shipped in v0.11.0 — conformance kit hardening (the TCK's third-party surface).**
> Announced ahead of the release that shipped it:
>
> - **`hekma-conformance` additive surface** (path-only crate, no crates.io bump): `run_conformance_with` + `TckConfig` (per-section timeout, a CALLER-OWNED state root, typed section selection) — the default `run_conformance` stays byte-identical; the report shape is unchanged (schema_version 1, subsets yield fewer entries). Caller roots must be FRESH (empty) and are exclusively one run's — a non-empty or uncreatable root is a named stage failure, which also kills the stale-artifact false-pass and fixed-name-collision classes.
> - **Read routing + error honesty**: every read with an existing public seam routes through it (log polls via `read_agent_log`, metering source via `fleet_entry`, the `--dump` pair via `adapter::resolve` with documented resolve-from-source semantics); DB errors no longer masquerade as zero rows (named errors, propagated immediately); pre-section failures carry their own stage prefix (state root / engine open / registration / capabilities / snapshot read — no more blanket "registration failed").
> - **The `--dump` subject-delivery proof convention** (Adapter Contract docs): a manifest adapter that declares config delivery SHOULD provide a `--dump` seam; the TCK's memory section now proves the SUBJECT received the delivered values through it (dump-carrying adapters mapping `memory.dir` to a non-env target skip the leg honestly — the probe twin remains the proof).

> **Shipped in v0.11.0 — ACP verified against real OpenCode + Hermes agents.** opencode v2's native ACP server (`opencode acp`) is a run-verified `acp`-kind backend (`acp.command = opencode`, `acp.args = acp`; verified at `v2.0.28` — full prompt turn, reply retained, clean stop), and Hermes via `hermes-acp` carries a real-run pin (`v0.21.7+500.g8f81791`). New opt-in turn-completion smokes (`HEKMA_TEST_REAL_AGENT_TURNS=1`) prove full turns against both; the real opencode dialect shapes are pinned against the contract twin. No engine behavior changed — validation and docs moved forward (`docs/agents.md`).

> **Shipped in v0.11.0 — detached continuation.** A detached instance is now ONE Run across commands: per-run usage totals and the breach latch survive engine changes (once per Run, not once per command); `list`/`show` gain a supervision indicator (`detached`/`session`/`—`, plus the additive `supervision` `--json` field carrying the new public `Supervision` enum); an OPERATOR-paused detached child is SIGCONT-resumed at the releasing command's exit (never left frozen and unsupervised), while a BUDGET-BREACH pause deliberately stays frozen into the enforcement-free between-commands window (surfaced with a note naming why); and `logs --follow` streams a detached agent's between-commands output from the raw capture with an un-attributed qualifier on stderr. `hekma-engine` → **0.7.0** (additive engine surface: `read_raw_output_since`, `SpawnRecord.run_id`, the DEFAULTED `StateStore::set_spawn_run_id`, the public `Supervision` enum, and the NEW exhaustive-match arm `TransitionCause::DetachedResumed` — hosts matching `TransitionCause` exhaustively need the arm).

> **Shipped in v0.11.0 — port-level memory-backing kind invariant (hardening batch).** The state store now refuses a re-attach that changes the attached kind (`StoreError::MemoryBackingKindConflict`, new exhaustive-enum variant; detach first, then attach). CLI behavior is unchanged — the registry always enforced this. `hekma-engine` → **0.7.0** (shipped in v0.11.0).

> **Compatibility notice — shipped in v0.9.0 (Adapter Contract v1 freeze; announced ahead per the deprecation policy).**
> Per the deprecation policy ratified by Islam on 2026-09-04 (*within a major, deprecations announced ≥1 minor ahead via CHANGELOG/RELEASE_NOTES + doc notices; removals only at next major; enforced by semver-checks CI*):
>
> - **The Adapter Contract is frozen at v1 (`1.0.0`)**. The engine negotiates at registration: a manifest with a different contract **major** fails to load naming both versions and the rule (*compatible iff the major versions match*). Pre-v1 `0.x` values are not grandfathered — set `contract_version = "1.0.0"` in your `adapter.toml`. Strict `X.Y.Z` parsing; prerelease/build suffixes negotiate by major. See the new [Adapter Contract](adapter-contract.md#versioning) page.
> - **New `--json` surface on the memory commands** (the ONE announced key-set edit, frozen with contract v1): `kt agent memory attach --json` emits `{ schema_version, instance, kind, guarantee, dir, declared }` with the typed snake_case strings (`filesystem`/`native`, `managed_dir_byte_durable`/`home_persistence_only`); `kt agent memory detach --json` emits `{ schema_version, instance }`. Human output is unchanged; the Story 4-3 frozen key-set assertions were re-pinned in the same change and no other frozen set moved.
> - `[interaction].channel` accepts `"http"` in addition to `"stdio"` (additive vocabulary; the engine does not branch on it in v1).
> - The CI `semver` job's cache is version-keyed, version-verified on restore, and conditionally saved (AI-3); it now also runs an armed in-repo baseline check against the contract-v1 freeze commit (any breaking public-surface change vs the freeze baseline fails CI — announced or not; announcement enforcement is review discipline until the crates.io baseline exists), while the crates.io-published-baseline comparison remains dormant (notice-only) until the crates publish (story 7-4).
> - **`ConformanceReport` (the conformance Test Kit's report) carries `contract_version`** — the Adapter Contract version the run was negotiated under. Additive and `#[serde(default)]`; archived `schema_version: 1` reports still deserialize; the schema version stays `1`.
> - **`AgentAdapter` default lifecycle bodies return a new `Unavailable` reason string** (frozen-v1 surface text change, an announced, compatibility-neutral wording fix in place (the ratified deprecation policy's >=1-minor / remove-at-major clauses govern type and key-set removals, not correcting stale text)): the stale seed text ("…not implemented until story 1-4") becomes "this adapter does not implement lifecycle ops (the trait's inert default body)". Text-only — no types, variants, or key-sets change.
>
> *Placement note: this banner sits above the first `## ` heading deliberately — `scripts/generate_release_docs.py::upsert_release_section` inserts generated release sections above the first `## ` heading, so a `## Unreleased` heading would be buried at the next tag; the header region is never touched. At the release cut that ships the freeze, move this content into the release section and delete the banner.*

> **Embedding distribution — PUBLISHED (v0.7.0, 2026-09-09).**
> The epic's distribution capstone executed on Islam's explicit go (release issue #176): the three library crates are on crates.io. **Shipped in-repo:** the embedding quickstart — a complete host example (`crates/ktesio-engine/examples/embedding-quickstart.rs`) linking only the engine's public facade (and nothing else — no test fixtures, no helper crates), which CI compiles on all three OS legs and RUNS hermetically on ubuntu; the new [Embedding the engine](embedding.md) page (git-pinned dependency form, facade surface, event-bus contract, walkthrough); the publish runbook — every held action (publish-flag flip → `cargo publish -p ktesio-adapter-api` → `-p ktesio-adapters-hermes` → `-p ktesio-engine` → the `vX.Y.Z` tag → the Homebrew tap verification) with exact commands, preconditions, and order in [the release process](release-process.md#publishing-the-engine-crates); and the `ktesio-engine` in-repo semver baseline armed in CI alongside `ktesio-adapter-api`'s (each crate guarded against its own freeze commit — the engine's embedding surface froze with story 7-3). Hosts depend on the published crates (`ktesio-engine = "0.1"`); the git-pin guidance remains as a fallback. The tag releases the `ktesio` CLI (0.7.0), the binaries, and the Homebrew tap update in the same sweep.

> **Epic 7 — the engine becomes an embeddable library: event bus, embed-clean guarantee, measured performance budgets.**
> Three headline surfaces of the embedding epic are new and shippable in-repo today (all three library crates now on crates.io):
>
> - **The engine event bus** (story 7-2): subscribe to the engine's committed events without polling — `Engine::subscribe()` (async, a raw broadcast receiver) and `Blocking::subscribe()` (sync, an `EventSubscription` whose `recv`/`try_recv` bridge through the engine runtime). Every payload is a versioned serde struct (`EngineEvent` wrapping lifecycle `TransitionEvent`, `BudgetBreachEvent`, and `UsageUpdateEvent` — each carrying its own `schema_version`, the exact wire shapes `kt --json` documents). The bus is bounded at `EVENT_BUS_CAPACITY` (1024): a subscriber that falls behind observes `Lagged(n)` naming the dropped prefix and resynchronizes at the tail — a slow subscriber can never stall supervision. Delivery is at-most-once in the crash window between a durable append and its publish; the durable record stays complete, the query APIs (`transition_events`, `budget_breach_events`, ledger reads) read the past directly, and `resync_events` (Epic 10, below) now heals that window in one call.
> - **The embed-clean guarantee** (story 7-3): the engine embeds into a host's process cleanly — no stdin reads, no interactive prompts, no TTY detection, no host-environment mutation, and no process-global handlers or global state (several engines coexist in one process, each rooted at its own state directory). The full API is reachable behind the `blocking()` facade — the same surface `kt` itself drives — and CI audits the guarantee durably (a two-engine collision test, a source-level no-TTY/no-prompt/no-global-state audit with narrow named allowlist entries, and a whole-crate blocking-coverage inventory).
> - **The performance budgets are measured, not assumed** (story 7-5): the NFR-4 budgets — reads < 1 s on a 25-instance Fleet; supervision overhead ≤ 2% CPU and ≤ 50 MiB RSS per running instance — are benchmarked by a real harness (`crates/ktesio-engine/examples/perf-budgets.rs`) on a real running fixture, gated in CI by a dedicated ubuntu `perf-budgets` job whose JSON report is the measured record (reads p99 and RSS gate hard everywhere; CPU gates strict locally with the documented ×1.5 shared-runner tolerance over the median of three windows in CI). See [Testing](testing.md#performance-budgets-nfr-4-story-75).

> **Epic 10 — embedder hardening: crash-window resync, host-owned diagnostics, ratified subscriber budgets.**
> Three new public surfaces of the embedding epic, additive throughout (the semver gate sees new items, never a breaking change):
>
> - **`resync_events` + `ResyncCursor`/`ResyncBatch`** (story 10-3): the one-call remedy for the event bus's documented at-most-once crash window — `Engine::resync_events(name, after)` / `Blocking::resync_events` read the instance's COMMITTED truth (transitions, breaches, ledger rows) past a per-family cursor and return it as the exact `EngineEvent` payloads the live bus delivers, plus the cursor to continue from (idempotent; serializes snake_case so a host can persist it). Crash-recovery reads are torn-tail tolerant — one unparseable trailing line carrying the torn-append signature (no final newline) is skipped, with the skip SURFACED on `ResyncBatch::torn_tail_skipped` (an additive `#[serde(default)]` field — archived batches still deserialize); every other malformed line is a typed error. A cursor past a family's committed count (a truncated/rotated log) is a typed error naming the family and both counts — never a silent re-delivery. Both combine orders are documented with their tradeoffs: subscribe-first is gap-free (dedup the overlap with your cursor), resync-first needs a quiescent agent to be gap-free.
> - **`DiagnosticSink` + `Engine::open_with_diagnostics` / `with_diagnostics` / `Blocking::with_diagnostics`** (story 10-2): route the engine's two stderr diagnostics (the DC-10 memory-delivery notice and the enforcement breadcrumb) into a host-provided `Arc<Mutex<Box<dyn Write + Send>>>` — same bytes, one line each. Install at open (in place before any supervision work) or rotate any time later (the outgoing writer is flushed on rotation); write errors AND write panics are best-effort swallowed (a host bug never unwinds through supervision); installing is one-way — it replaces, never removes, so returning to the stderr default means re-opening the engine. With no sink, the stderr behavior is byte-identical (pinned by a subprocess suite), and with a sink installed stderr stays silent.
> - **Ratified subscriber-active budgets** (story 10-3): the perf-budgets harness gains a subscriber-overhead addendum with three hard gates on the one-active-subscriber deltas vs the zero-subscriber baseline — CPU Δ ≤ 0.25 percentage points, RSS Δ ≤ 2 MiB, read-p99 Δ ≤ 100 ms per running instance (strict locally; the documented ×1.5 shared-runner tolerance in CI) — ratified from measured deltas recorded in [Testing](testing.md#performance-budgets-nfr-4-story-75).
> - **Audit teeth**: the embed-clean audit pins the sink plumbing count==1 (the emission choke point, both routes into it, the single stderr default arm) and its stdio-reach scan covers fully-qualified, bare imported-path, and hand-written `_print` write forms — a stdio write via an imported path cannot evade the single-writer count.

> **ktesio-engine 0.3.0 — the epic-12 breaking release (published 2026-09-16, Islam's explicit go; announced ahead in the epic-12 PR).**
> The engine's crate version moves 0.2.0 → 0.3.0 to carry story 12-1's detached-start surface — the CI semver gate's crates.io loop flagged all three against the published 0.2.0 (its second real firing):
>
> - **`EngineError::DetachRefused` is a NEW variant on the exhaustive `EngineError` enum**: a `--detach` start of an engine-observed instance is refused with a named reason (its loopback metering listener dies with the CLI command — the same loud strand as adoption), never a silent fallback to attached. Host `match`es over `EngineError` need the new arm (or a `_` wildcard).
> - **`SpawnRecord` gains the pub field `detach`** — exhaustive struct literals over `SpawnRecord` in host code need the new field.
> - **`ProcessBackend::adopt` takes a second parameter (`detached: bool`)** — port-trait implementors must update the signature (the Windows backend's adopted shape is inherently drop-disarmed; the Unix backend uses the flag to re-hold a detached record's handle with its Drop disarmed).
> - Hosts on the crates.io pin move `ktesio-engine = "0.2"` → `"0.3"` (embedding.md); the git-pin alternative is unchanged.

> **ktesio-engine 0.2.0 — the library's first breaking release (published 2026-09-15, Islam's explicit go; announced ahead in PR #181).**
> The engine's crate version moves 0.1.0 → 0.2.0 to carry the epic-11 surface extension that the CI semver gate flagged (its first real firing — first against the in-repo freeze baseline, then against the PUBLISHED 0.1.0 baseline once the crates.io release-to-release loop armed):
>
> - **`EngineError::ResumeUnsupported` is a NEW variant on the exhaustive `EngineError` enum** (AI-7, story 11-1): a `resume` on a PAUSED instance whose adapter declares pause `unsupported` for the current OS fails fast with a DEDICATED diagnostic — it names the state, the adapter's pause declaration, and the escape hatch (`stop` works without pause support) — instead of the bare pause-unsupported error that would strand the operator. Downstream `match`es over `EngineError` in host code need the new arm (or a `_` wildcard); NOTHING else on the engine surface moved (semver-checked release-to-release against published 0.1.0, and against the in-repo freeze baseline `bee7d48` on every push).
> - Hosts on the crates.io pin move `ktesio-engine = "0.1"` → `"0.2"`; the git-pin alternative is unchanged (see [Embedding the engine](embedding.md)).
> - `ktesio-adapter-api` and `ktesio-adapters-hermes` are unchanged at 0.1.0 — no republish.

> **Hekma — the v0.8.0 rename (Ktesio → Hekma), shipped in v0.8.0.**
> The product formerly released as Ktesio ships as **Hekma**: the commands are `hekma` (primary) and `hkm` (short alias — same CLI, both standalone); the crate is `hekma` (the `ktesio` crate is frozen at 0.7.0 on crates.io, preserved, never yanked); the engine family continues its line as `hekma-engine` 0.4.0, `hekma-adapter-api` 0.2.0, `hekma-adapters-hermes` 0.2.0; the Homebrew formula renames in the same tap to `ktesio/tap/hekma`; docs live at `hekma.ktesio.dev`. **Ktesio remains the publisher** — Hekma is a ktesio.dev project; the license (Ktesio Noncommercial-Attribution License 1.0.0) is unchanged in this release (v0.9.0 moved Hekma to Apache-2.0).
> **For `kt` users (deliberate, no compatibility window):** old `kt` binaries cannot self-update to 0.8.0 — release archives carry only the `hekma-*` family. Re-run the installer (`curl -fsSL https://cli.ktesio.dev/hekma/install.sh | sh`), or `cargo install hekma --force`, or `brew upgrade ktesio/tap/hekma`. **Your data is untouched** — the same state directory is read, nothing is moved or reset; `KTESIO_*` environment settings keep working (with new `HEKMA_*` aliases); JSON output, exit codes, the `KTESIO_USAGE` sentinel, `HERMES_HOME`, and the adapter contract are unchanged. Full details: the [migration guide](migration.md).

## v0.11.0

Comparison: [v0.9.0...v0.11.0](https://github.com/Ktesio/hekma/compare/v0.9.0...v0.11.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [hekma-v0.11.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [hekma-v0.11.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [hekma-v0.11.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [hekma-v0.11.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [hekma-v0.11.0-checksums.txt](https://github.com/Ktesio/hekma/releases/download/v0.11.0/hekma-v0.11.0-checksums.txt) | - |

### ACP backend support (the builtin `acp` kind)

- **The new builtin `acp` kind** (`hekma agent register <name> --kind acp` + the `acp.command`/`acp.args` config keys): any agent that speaks the Agent Client Protocol (ACP) v1 — JSON-RPC over newline-delimited stdio — runs under full Hekma supervision with no per-agent adapter work. `send` writes one `session/prompt` turn (it returns immediately; the turn's chunks and stop reason stream into the output log and events); `stop` sends `session/cancel` before the normal termination ladder; a second `send` while a turn is in flight is refused with a typed, surfaced error. Client capabilities advertised are the protocol default (no fs/terminal/elicitation in v1); an agent's `session/request_permission` is answered denied with a surfaced diagnostic. A detached acp start fails to launch (exit 1) because the transport needs the pipe halves; start it without `--detach`.
- **`EngineError::AcpTurnInFlight` is a NEW variant on the exhaustive `EngineError` enum** (the in-flight refusal's typed surface). Hosts matching `EngineError` exhaustively need the new arm (or a `_` wildcard). It maps into the existing exit-code row 4 — the frozen table gains no new number.
- **`SpawnSpec` gains a public `pipe_stdout` field, and the `ProcessBackend` trait gains `take_stdin`/`take_stdout`** — the transport takes exclusive ownership of the child's stdio halves (the reader appends every raw line back to the instance's `agent.log`, keeping the AD-12 record honest). The trait methods are DEFAULTED (returning `None`), so existing backend implementations keep compiling unchanged; only exhaustive `SpawnSpec` constructions outside the crate need the new field. `hekma-engine` is **0.7.0** in this release.
- **ACP usage metering (this epic's explicit priority)**: ACP's standard `usage_update` is context-grain (session window tokens) and is surfaced as context usage only — never fabricated into the billing ledger. Billing-grade token counts (input/output/**cached**) arrive via the epic's tiered paths (the engine-observed base-URL channel or the stderr sentinel); instances with no source show the honest not-available marker naming the gap. Cached tokens become first-class across the whole metering pipeline (parse/ledger/rate/budgets/surfaces) for every kind.
- **Deprecation — the `hermes` kind is deprecated in favor of `--kind acp`.** Hermes Agent speaks the Agent Client Protocol natively (its `hermes-acp` entry point), so new registrations should use the `acp` kind (set `acp.command`/`acp.args` to the `hermes-acp` executable). The `hermes` kind keeps working **unchanged** — an announcement, not a removal — and per the CLI-surface deprecation policy it can be removed only at a future MAJOR release, announced ahead in these notes and the docs. Migration parity ships with the `acp` kind: metering continues through the self-reported usage sentinel (stderr under `acp`, whose stdout is the protocol stream; cached tokens included), and a `filesystem` Memory Backing still delivers the managed dir as `HERMES_HOME` (the `memory attach --json` `declared` fact reads `true` for both kinds).

### Features

- perf-budgets baseline trend tracking — ratchet, committed baseline, documented updates (#285) ([186da69](https://github.com/Ktesio/hekma/commit/186da69))
- TCK hardening — public seams, error honesty, stage-differentiated failures, configurability, --dump convention (#282) ([65e7b45](https://github.com/Ktesio/hekma/commit/65e7b45))
- detached continuation — one Run across commands, breach-once, honest logs, supervision indicator (#281) ([9a2ceaa](https://github.com/Ktesio/hekma/commit/9a2ceaa))
- memory-backing invariant + adoption park-loss note + detached reaper (hardening batch 2) (#232) ([a5a763a](https://github.com/Ktesio/hekma/commit/a5a763a))
- ACP backend support — epic opened, spec stage complete, story 14-1 (the transport core) (#193) ([1e71389](https://github.com/Ktesio/hekma/commit/1e71389))

### Fixes

- memory attach/detach × start atomicity — durable-store transactions close the cross-process windows (#286) ([7c73d60](https://github.com/Ktesio/hekma/commit/7c73d60))
- Windows detached stdio write-end leak (root-caused) + x86-scoped CI skip (#283) ([800934c](https://github.com/Ktesio/hekma/commit/800934c))
- keep the previous-tag lower bound in pre-tag release-docs rehearsals (#278) ([9583b4a](https://github.com/Ktesio/hekma/commit/9583b4a))
- drop the direct postcss dev-dependency that conflicts with its override (#273) ([4bc791e](https://github.com/Ktesio/hekma/commit/4bc791e))
- record session/cancel delivery on the engine-attributed log (#266) ([4766352](https://github.com/Ktesio/hekma/commit/4766352))
- override transitive katex to >=0.18.2 (prototype-pollution gadget, GHSA-238p-pmpm-9mq7) (#256) ([ba3017a](https://github.com/Ktesio/hekma/commit/ba3017a))
- repin the conformance-kit git example — the pinned rev predates the crate rename (#252) ([68c1f42](https://github.com/Ktesio/hekma/commit/68c1f42))
- canonical /docs/ migration URL in generated release bodies (#251) ([597033a](https://github.com/Ktesio/hekma/commit/597033a))
- Apache-2.0 wording and the source-install path (#243) ([016c137](https://github.com/Ktesio/hekma/commit/016c137))
- docs probe follows the /docs/ mount — flat-URL reds, latent pipefail false-red (#249) ([7ab76f9](https://github.com/Ktesio/hekma/commit/7ab76f9))
- follow the narrowed OS-cfg allowlist in the in-repo CI-string pin (#235) ([5057851](https://github.com/Ktesio/hekma/commit/5057851))
- semver job script — close the both-graph case my shim insertion broke; add bash -n gate for every embedded workflow script ([0a02c2f](https://github.com/Ktesio/hekma/commit/0a02c2f))

### Documentation

- epic-15 closeout — retrospective, tracker repair, spec closeouts (#287) ([ea1a9f0](https://github.com/Ktesio/hekma/commit/ea1a9f0))
- refresh TRADEMARK, SPONSORS, SUPPORT to the post-rename identity (#276) ([a186a7a](https://github.com/Ktesio/hekma/commit/a186a7a))
- fix the source-install clone dir and state-path examples (#261) ([cae38b0](https://github.com/Ktesio/hekma/commit/cae38b0))
- update release notes for v0.9.0 (#191) ([6b55c81](https://github.com/Ktesio/hekma/commit/6b55c81))
- Ktesio attribution on the docs home page ([15fcafd](https://github.com/Ktesio/hekma/commit/15fcafd))
- clarify the ktesio.dev attribution line ([d78f3b5](https://github.com/Ktesio/hekma/commit/d78f3b5))

### Tests

- make the supervision-indicator and raw-follow tests Windows-honest (#284) ([3191699](https://github.com/Ktesio/hekma/commit/3191699))
- verify the acp kind against real opencode + hermes-acp agents (#280) ([e839265](https://github.com/Ktesio/hekma/commit/e839265))
- pin the non-UTF-8 stdout read-failure death (#277) ([9f58225](https://github.com/Ktesio/hekma/commit/9f58225))
- pin the resume result line + gap/context/malformed-layer absence arms (#274) ([c11840d](https://github.com/Ktesio/hekma/commit/c11840d))
- drop secret-tainted steering values from assert panics (#272) ([192f3b0](https://github.com/Ktesio/hekma/commit/192f3b0))
- pin the open-fault mapping, spawn-record pass-through, and steering degradation arms (#271) ([548844c](https://github.com/Ktesio/hekma/commit/548844c))
- pin the failed-stop breach breadcrumb + config-fault disarm (#267) ([1d71bdb](https://github.com/Ktesio/hekma/commit/1d71bdb))
- pin the resume divergence ladder + stuck-poll error map (#265) ([1205b2f](https://github.com/Ktesio/hekma/commit/1205b2f))
- pin the crash-cause vocabulary + row-gone + sibling-corroboration arms (#263) ([cf168cf](https://github.com/Ktesio/hekma/commit/cf168cf))
- serialize the state-dir env tests behind a shared lock (#260) ([1d743cd](https://github.com/Ktesio/hekma/commit/1d743cd))
- pin the not-draining send timeout and poisoned-channel refusal (#259) ([74fd289](https://github.com/Ktesio/hekma/commit/74fd289))
- pin the reader's tolerance + stream-death arms (#258) ([04b61ab](https://github.com/Ktesio/hekma/commit/04b61ab))
- pin the adapter-snapshot write-failure rollback arm (#257) ([4d4dd23](https://github.com/Ktesio/hekma/commit/4d4dd23))
- pin the --follow rotation notice (stderr-only, no NDJSON leak) (#255) ([8f30db1](https://github.com/Ktesio/hekma/commit/8f30db1))
- pin the TCK config section's swallowed pass-through failure arm (#253) ([8c51228](https://github.com/Ktesio/hekma/commit/8c51228))
- pin the self-reported metering fleet-equality failure arm (#254) ([f2a8632](https://github.com/Ktesio/hekma/commit/f2a8632))
- scrub inherited HERMES_HOME in the hermes e2e; visible opt-out for the real-agent smokes (#250) ([f219920](https://github.com/Ktesio/hekma/commit/f219920))
- full restoration — 95% gate (guard fix + 40-min budget + all restoration tests) (#238) ([763b632](https://github.com/Ktesio/hekma/commit/763b632))
- restoration batch 2 — start-time memory-dir guard arms + the AI-12 environmental-cap test ([c470764](https://github.com/Ktesio/hekma/commit/c470764))
- seven duplicate manifest-writer copies → the shared fixture builder (#233) ([d9a9b22](https://github.com/Ktesio/hekma/commit/d9a9b22))

### CI

- fix the duplicate env: key that startup-failed the workflow (#239) ([c22928f](https://github.com/Ktesio/hekma/commit/c22928f))
- raise the test-job budget 25 -> 40 minutes (the suite outgrew the wall) (#237) ([0b62590](https://github.com/Ktesio/hekma/commit/0b62590))

### Maintenance

- re-anchor the canonical baseline from the CI leg's own run (#289) ([3471f0e](https://github.com/Ktesio/hekma/commit/3471f0e))
- bump hekma to 0.11.0 — the backlog clear-out + engine 0.7.0 minor (#288) ([a074810](https://github.com/Ktesio/hekma/commit/a074810))
- bump hekma to 0.10.0 — the ACP + engine-hardening minor (#279) ([7a757c5](https://github.com/Ktesio/hekma/commit/7a757c5))
- bump rustls to 0.23.46 for RUSTSEC-2026-0346..0349 (#275) ([c1bbef1](https://github.com/Ktesio/hekma/commit/c1bbef1))
- bump the cargo-dependencies group with 4 updates (#268) ([2a98c21](https://github.com/Ktesio/hekma/commit/2a98c21))
- bump the docs-dependencies group in /docs with 6 updates (#270) ([825e757](https://github.com/Ktesio/hekma/commit/825e757))
- bump the github-actions group with 2 updates (#269) ([b37459d](https://github.com/Ktesio/hekma/commit/b37459d))
- raise engines floor to match katex 0.18 toolchain (#262) ([10bf3c1](https://github.com/Ktesio/hekma/commit/10bf3c1))
- bump sharp from 0.35.4 to 0.35.5 in /docs (#247) ([04d6aeb](https://github.com/Ktesio/hekma/commit/04d6aeb))
- bump lodash-es from 4.17.23 to 4.18.1 in /docs (#246) ([74bb929](https://github.com/Ktesio/hekma/commit/74bb929))
- bump source-map-js from 1.2.1 to 1.2.2 in /docs (#245) ([22ec402](https://github.com/Ktesio/hekma/commit/22ec402))
- bump the docs-dependencies group across 1 directory with 8 updates (#244) ([1a087ed](https://github.com/Ktesio/hekma/commit/1a087ed))
- bump dompurify from 3.4.15 to 3.4.16 in /docs (#241) ([ecdfa96](https://github.com/Ktesio/hekma/commit/ecdfa96))
- bump sharp from 0.35.3 to 0.35.4 in /docs (#178) ([b0897aa](https://github.com/Ktesio/hekma/commit/b0897aa))
- bump baseline-browser-mapping from 2.10.33 to 2.11.25 in /docs (#226) ([263eeb1](https://github.com/Ktesio/hekma/commit/263eeb1))
- bump the docs-dependencies group across 1 directory with 11 updates (#183) ([362220c](https://github.com/Ktesio/hekma/commit/362220c))
- bump the github-actions group across 1 directory with 2 updates (#134) ([fae5ef2](https://github.com/Ktesio/hekma/commit/fae5ef2))
- bump the cargo-dependencies group across 1 directory with 14 updates (#240) ([321270e](https://github.com/Ktesio/hekma/commit/321270e))
- record the Windows CI flake family (epic-12 item 95 extension) (#236) ([6489018](https://github.com/Ktesio/hekma/commit/6489018))
- CI + docs + test-hygiene batch (hardening backlog, part 1) (#231) ([d28c94e](https://github.com/Ktesio/hekma/commit/d28c94e))
- apply the confirmed action-item status batch (Islam, 2026-09-22) ([37482d7](https://github.com/Ktesio/hekma/commit/37482d7))
- move the semver baselines to the epic-14 squash (1e71389) — PR #193 merge checklist (#229) ([2014dea](https://github.com/Ktesio/hekma/commit/2014dea))
- retire the GitHub-issue mirror — project tracking migrated to Fibery (#228) ([efc4b8b](https://github.com/Ktesio/hekma/commit/efc4b8b))
- sprint-record closeout + epic-13 (supervisor split A+B implemented) (#192) ([7f4454e](https://github.com/Ktesio/hekma/commit/7f4454e))

### Other Changes

- the five product calls, drafted for ratification (PC-1..PC-5) (#234) ([b10eaeb](https://github.com/Ktesio/hekma/commit/b10eaeb))
- the owed retros — epics 10, 13, 14 (accepted-with-open-items) (#230) ([bf0c575](https://github.com/Ktesio/hekma/commit/bf0c575))

## v0.9.0

Comparison: [v0.8.1...v0.9.0](https://github.com/Ktesio/hekma/compare/v0.8.1...v0.9.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [hekma-v0.9.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [hekma-v0.9.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [hekma-v0.9.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [hekma-v0.9.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [hekma-v0.9.0-checksums.txt](https://github.com/Ktesio/hekma/releases/download/v0.9.0/hekma-v0.9.0-checksums.txt) | - |

### Features

- fully OSS — Apache-2.0, NOTICE added, CLA retained (v0.9.0) ([14fbf77](https://github.com/Ktesio/hekma/commit/14fbf77))

### Fixes

- sidebar brand + crates link still said Ktesio — the layout config escaped the rename ([249e300](https://github.com/Ktesio/hekma/commit/249e300))

### Documentation

- 'A Ktesio project ↗' -> ktesio.dev in the docs sidebar ([ee007b7](https://github.com/Ktesio/hekma/commit/ee007b7))
- update release notes for v0.8.1 (#190) ([1b9b048](https://github.com/Ktesio/hekma/commit/1b9b048))
- update release notes for v0.8.0 (#189) ([de0071e](https://github.com/Ktesio/hekma/commit/de0071e))

### Maintenance

- retrigger pages deploy (sidebar attribution) ([c49eaf3](https://github.com/Ktesio/hekma/commit/c49eaf3))

## v0.8.1

Comparison: [v0.8.0...v0.8.1](https://github.com/Ktesio/hekma/compare/v0.8.0...v0.8.1)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [hekma-v0.8.1-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [hekma-v0.8.1-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [hekma-v0.8.1-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [hekma-v0.8.1-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [hekma-v0.8.1-checksums.txt](https://github.com/Ktesio/hekma/releases/download/v0.8.1/hekma-v0.8.1-checksums.txt) | - |

### Fixes

- matrix REPO -> Ktesio/hekma (canonical post-rename) ([3377a2d](https://github.com/Ktesio/hekma/commit/3377a2d))
- drop v0.6.0 from the matrix floor — no GitHub release exists ([f2b7794](https://github.com/Ktesio/hekma/commit/f2b7794))
- matrix harness — assert empty-fleet JSON correctly on pre-fleet hops ([24900ec](https://github.com/Ktesio/hekma/commit/24900ec))

### Documentation

- brew trust-gate note (verified live during the v0.8.0 cutover) ([6b2f4ed](https://github.com/Ktesio/hekma/commit/6b2f4ed))

### Maintenance

- v0.8.1 — canonical URLs to Ktesio/hekma; docs probe drops the retired legacy host ([74fdcae](https://github.com/Ktesio/hekma/commit/74fdcae))

## v0.8.0

Comparison: [v0.7.0...v0.8.0](https://github.com/Ktesio/ktesio/compare/v0.7.0...v0.8.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [hekma-v0.8.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [hekma-v0.8.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [hekma-v0.8.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [hekma-v0.8.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [hekma-v0.8.0-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.8.0/hekma-v0.8.0-checksums.txt) | - |

### Features

- Hemaka — the v0.8.0 rename (Ktesio → Hemaka) (#187) ([ad0feaf](https://github.com/Ktesio/ktesio/commit/ad0feaf))
- durable detach + the production-usable observed channel (#184) ([49da96b](https://github.com/Ktesio/ktesio/commit/49da96b))
- bump ktesio-engine to 0.2.0 — the announced breaking release ([d087ed0](https://github.com/Ktesio/ktesio/commit/d087ed0))
- epic 11 — Technical Debt & Process Cleanup (all 7 stories) (#181) ([bee7d48](https://github.com/Ktesio/ktesio/commit/bee7d48))
- epic 10 — consolidate & harden the embedding surface (#180) ([b590dc8](https://github.com/Ktesio/ktesio/commit/b590dc8))

### Fixes

- correct the product name — Hemaka → Hekma, maka → hkm (#188) ([54dc79c](https://github.com/Ktesio/ktesio/commit/54dc79c))
- adopted Windows stop could never confirm death — add SYNCHRONIZE + exit-code probe ([c6ecadb](https://github.com/Ktesio/ktesio/commit/c6ecadb))

### Documentation

- v0.8.0 cutover — publishes recorded, embedding flip, fresh semver baselines @54dc79c ([ba7406d](https://github.com/Ktesio/ktesio/commit/ba7406d))
- 0.3.0 published — docs flip + decision log (Islam's go) ([4299bde](https://github.com/Ktesio/ktesio/commit/4299bde))
- step-5 flip — ktesio-engine 0.2.0 is LIVE; pins move to "0.2" ([fa76eaa](https://github.com/Ktesio/ktesio/commit/fa76eaa))
- announce engine 0.2.0 (the first breaking library release); record the go + the semver-baseline KEEP decision ([5152977](https://github.com/Ktesio/ktesio/commit/5152977))
- record the v0.7.0 manual tap push in the decision log ([5747d50](https://github.com/Ktesio/ktesio/commit/5747d50))

### Tests

- bounded reader grace (no join) in the detach harness — the hang is a PRODUCT finding ([56ee766](https://github.com/Ktesio/ktesio/commit/56ee766))
- in-harness progress markers (entry / post-spawn / 10s ticks) for the Windows detach hang ([66654e1](https://github.com/Ktesio/ktesio/commit/66654e1))
- incremental pipe readers + non-blocking timeout dump in the detach harness ([e5092ce](https://github.com/Ktesio/ktesio/commit/e5092ce))
- kill-before-join in the bounded harness — the join deadlocked the dump ([d773932](https://github.com/Ktesio/ktesio/commit/d773932))
- the detach-test forensic dump goes to stdout (nextest TMT shows stdout only) ([2e5546d](https://github.com/Ktesio/ktesio/commit/2e5546d))
- bounded legs + forensic dump in the 12-1 detach CLI test ([139f7c2](https://github.com/Ktesio/ktesio/commit/139f7c2))
- detach-leg markers on stdout (nextest TMT shows stdout only) ([40be515](https://github.com/Ktesio/ktesio/commit/40be515))
- leg markers in the 12-1 detach CLI test (Windows hang triage) ([08ae1d5](https://github.com/Ktesio/ktesio/commit/08ae1d5))

### Maintenance

- lockfiles for the one-shot ktesio-* deprecation shims (v0.8.0 release series) ([f8d6fb1](https://github.com/Ktesio/ktesio/commit/f8d6fb1))
- record the 12-1 Windows findings — SYNCHRONIZE stop fix landed; the stdio pipe-hold gap routed ([a7fcc1b](https://github.com/Ktesio/ktesio/commit/a7fcc1b))
- bump ktesio-engine to 0.3.0 — the epic-12 breaking release ([394e660](https://github.com/Ktesio/ktesio/commit/394e660))
- point github-sync-map project number at the Ktesio org copy (project 3) ([d32570d](https://github.com/Ktesio/ktesio/commit/d32570d))
- point project links at the Ktesio org copy (project 3) ([3ec8f86](https://github.com/Ktesio/ktesio/commit/3ec8f86))
- update repository references for Ktesio org migration ([e05bc93](https://github.com/Ktesio/ktesio/commit/e05bc93))
- post-merge epic-12 followups — semver baseline to 49da96b, tracker done ([8842b8b](https://github.com/Ktesio/ktesio/commit/8842b8b))
- untrack the local .video_agent artifact + ignore it ([9ee4df7](https://github.com/Ktesio/ktesio/commit/9ee4df7))
- RATIFIED — AI-20/AI-47 applied verbatim as epic-12 (Islam: recommended across the board) ([27ecf07](https://github.com/Ktesio/ktesio/commit/27ecf07))
- AI-58 draft — the AI-20 + AI-47 product-call proposals (awaiting ratification) ([de78001](https://github.com/Ktesio/ktesio/commit/de78001))
- epic-11 retrospective — accepted-with-open-items, 7 action items ([5d84e7f](https://github.com/Ktesio/ktesio/commit/5d84e7f))
- epic-11 complete — flip 11-1..11-7 + epic to done (merged as bee7d48) ([1ef8439](https://github.com/Ktesio/ktesio/commit/1ef8439))
- bump the ktesio-engine semver baseline to the epic-11 merge commit (bee7d48) ([4e12ef8](https://github.com/Ktesio/ktesio/commit/4e12ef8))
- epic 11 opened — Technical Debt & Process Cleanup ([f99e670](https://github.com/Ktesio/ktesio/commit/f99e670))
- epic 11 opened — Technical Debt & Process Cleanup (sprint change proposal approved) ([2f2b763](https://github.com/Ktesio/ktesio/commit/2f2b763))
- epic-5 + epic-7 retrospectives complete ([29bff1d](https://github.com/Ktesio/ktesio/commit/29bff1d))
- epic 10 -> done (PR #180 merged as b590dc8); 10-1..10-3 -> done ([ba524c5](https://github.com/Ktesio/ktesio/commit/ba524c5))
- epic 10 opened — consolidate & harden the embedding surface (sprint change proposal approved) ([999164c](https://github.com/Ktesio/ktesio/commit/999164c))

### Other Changes

- is_multiple_of — the newer stable-clippy lint the CI gate runs ([35a7525](https://github.com/Ktesio/ktesio/commit/35a7525))

## v0.6.0

Ktesio is repositioned as an agent runner: `kt` runs AI agents like services — supervising their lifecycle, metering real token usage, and enforcing dollar budgets.

### Removed

- The legacy skill-manager command surface is **removed** at 0.6.0. The commands `kt init`, `kt install`, `kt search`, `kt upgrade`, `kt publish`, `kt list`, `kt show`, `kt doctor`, `kt uninstall`, and the `kt remove` alias no longer exist; `kt` is no longer a skills package manager.

### Changed

- The single canonical way to operate the Fleet is the agent runner under `kt agent …` — `kt agent list` and `kt agent show <name>` replace the removed top-level `kt list`/`kt show`, alongside `kt agent register`/`start`/`stop`/`pause`/`resume` and `kt agent config …`. See the [command reference](commands.md) for the full agent-runner surface.
- `kt --help` and the crate metadata now describe the agent runner rather than a skills package manager.
- Continuity is preserved: the `ktesio` crate name, the `kt` binary, the install channels, and `kt self-update` are unchanged.

## v0.5.0

Comparison: [v0.4.0...v0.5.0](https://github.com/Ktesio/ktesio/compare/v0.4.0...v0.5.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [ktesio-v0.5.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [ktesio-v0.5.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [ktesio-v0.5.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [ktesio-v0.5.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [ktesio-v0.5.0-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.5.0/ktesio-v0.5.0-checksums.txt) | - |

### Features

- add fumadocs documentation site ([ba48fe0](https://github.com/Ktesio/ktesio/commit/ba48fe0))

### Fixes

- migrate ureq usage for cargo dependency updates (#44) ([29de3e8](https://github.com/Ktesio/ktesio/commit/29de3e8))

### Documentation

- update release notes for v0.4.0 (#37) ([3fdf921](https://github.com/Ktesio/ktesio/commit/3fdf921))

### Maintenance

- bump version to 0.5.0 ([08c20ec](https://github.com/Ktesio/ktesio/commit/08c20ec))
- untrack BMAD artifacts and relicense under PolyForm Noncommercial 1.0.0 (#49) ([59c8d19](https://github.com/Ktesio/ktesio/commit/59c8d19))
- bump the docs-dependencies group in /docs with 4 updates (#42) ([d977de7](https://github.com/Ktesio/ktesio/commit/d977de7))
- bump actions/checkout from 6.0.2 to 6.0.3 in the github-actions group (#40) ([a90451b](https://github.com/Ktesio/ktesio/commit/a90451b))

### Other Changes

- ```text feat: add BMad Method v6.8.0 skills — agents, workflows, and core tools ([21a9ad1](https://github.com/Ktesio/ktesio/commit/21a9ad1))

## v0.4.0

Comparison: [v0.3.1...v0.4.0](https://github.com/Ktesio/ktesio/compare/v0.3.1...v0.4.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [ktesio-v0.4.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [ktesio-v0.4.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [ktesio-v0.4.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [ktesio-v0.4.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [ktesio-v0.4.0-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.4.0/ktesio-v0.4.0-checksums.txt) | - |

### Features

- add update notice and self-update (#34) ([5fcfb60](https://github.com/Ktesio/ktesio/commit/5fcfb60))
- add hosted installers (#36) ([2fe0f82](https://github.com/Ktesio/ktesio/commit/2fe0f82))

### Documentation

- update release notes for v0.3.1 (#32) ([6f50c2e](https://github.com/Ktesio/ktesio/commit/6f50c2e))

### Maintenance

- bump version to 0.4.0 ([580dfa1](https://github.com/Ktesio/ktesio/commit/580dfa1))
- add kt-release skill ([ff17e29](https://github.com/Ktesio/ktesio/commit/ff17e29))

## v0.3.1

Comparison: [v0.3.0...v0.3.1](https://github.com/Ktesio/ktesio/compare/v0.3.0...v0.3.1)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [ktesio-v0.3.1-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [ktesio-v0.3.1-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [ktesio-v0.3.1-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [ktesio-v0.3.1-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [ktesio-v0.3.1-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.3.1/ktesio-v0.3.1-checksums.txt) | - |

### Features

- discover fallback skills from agents directory (#31) ([634c99a](https://github.com/Ktesio/ktesio/commit/634c99a))

### Documentation

- merge install details into quickstart ([7913033](https://github.com/Ktesio/ktesio/commit/7913033))
- update quickstart install paths ([1a94d4f](https://github.com/Ktesio/ktesio/commit/1a94d4f))
- update release notes for v0.3.0 (#28) ([05651e6](https://github.com/Ktesio/ktesio/commit/05651e6))

### Maintenance

- bump version to 0.3.1 ([dc0965b](https://github.com/Ktesio/ktesio/commit/dc0965b))

## v0.3.0

Comparison: [v0.2.0...v0.3.0](https://github.com/Ktesio/ktesio/compare/v0.2.0...v0.3.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [ktesio-v0.3.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [ktesio-v0.3.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [ktesio-v0.3.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [ktesio-v0.3.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [ktesio-v0.3.0-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.3.0/ktesio-v0.3.0-checksums.txt) | - |

### Features

- show init adoption progress ([7ac8362](https://github.com/Ktesio/ktesio/commit/7ac8362))

### Fixes

- recognize publish docs examples ([8c1443c](https://github.com/Ktesio/ktesio/commit/8c1443c))

### Documentation

- update release notes for v0.2.0 (#27) ([12ce314](https://github.com/Ktesio/ktesio/commit/12ce314))

### Maintenance

- bump version to 0.3.0 ([dabb5a0](https://github.com/Ktesio/ktesio/commit/dabb5a0))

## v0.2.0

Comparison: [v0.1.1...v0.2.0](https://github.com/Ktesio/ktesio/compare/v0.1.1...v0.2.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [ktesio-v0.2.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [ktesio-v0.2.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [ktesio-v0.2.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [ktesio-v0.2.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [ktesio-v0.2.0-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.2.0/ktesio-v0.2.0-checksums.txt) | - |

### Features

- add dependency publish manifest model ([784a02b](https://github.com/Ktesio/ktesio/commit/784a02b))
- polish CLI terminal output (#26) ([86e13be](https://github.com/Ktesio/ktesio/commit/86e13be))
- add skills search and shorthand installs (#23) ([17b4e4d](https://github.com/Ktesio/ktesio/commit/17b4e4d))

### Documentation

- update release notes for v0.1.1 (#11) ([883c7a3](https://github.com/Ktesio/ktesio/commit/883c7a3))

### CI

- remove OCI release packaging (#24) ([2e9cc1d](https://github.com/Ktesio/ktesio/commit/2e9cc1d))

### Other Changes

- [codex] Add adoption CLI workflows (#17) ([d66f73f](https://github.com/Ktesio/ktesio/commit/d66f73f))
- [codex] Add README banner (#12) ([c41c7ed](https://github.com/Ktesio/ktesio/commit/c41c7ed))

## v0.1.1

Comparison: Initial release history

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [ktesio-v0.1.1-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [ktesio-v0.1.1-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [ktesio-v0.1.1-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [ktesio-v0.1.1-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| All | checksums | [ktesio-v0.1.1-checksums.txt](https://github.com/Ktesio/ktesio/releases/download/v0.1.1/ktesio-v0.1.1-checksums.txt) | - |

### Features

- improve cli visuals and help ([052ca93](https://github.com/Ktesio/ktesio/commit/052ca93))
- add release automation and open source polish ([f8ef392](https://github.com/Ktesio/ktesio/commit/f8ef392))
- Add GitHub CI pipeline for PR checks (#4) ([171de35](https://github.com/Ktesio/ktesio/commit/171de35))
- integrate GitHub issue tracking into task implementation and PR workflow ([4b4fdb7](https://github.com/Ktesio/ktesio/commit/4b4fdb7))
- add integration tests and improve unit test coverage ([2f6bf07](https://github.com/Ktesio/ktesio/commit/2f6bf07))
- add skill install fallback discovery ([7e6b43f](https://github.com/Ktesio/ktesio/commit/7e6b43f))
- add comprehensive documentation and test coverage ([b5fc1a5](https://github.com/Ktesio/ktesio/commit/b5fc1a5))
- implement agentic skills package manager CLI ([73e6ac3](https://github.com/Ktesio/ktesio/commit/73e6ac3))

### Fixes

- allow partial skill manifests ([a5f5dc4](https://github.com/Ktesio/ktesio/commit/a5f5dc4))
- install exported skill content safely ([2f525b2](https://github.com/Ktesio/ktesio/commit/2f525b2))

### Documentation

- mark dependabot updates merged ([a73ebeb](https://github.com/Ktesio/ktesio/commit/a73ebeb))
- clarify solo maintainer branch policy ([36a1b74](https://github.com/Ktesio/ktesio/commit/36a1b74))
- add repository audit checklist ([d978ca7](https://github.com/Ktesio/ktesio/commit/d978ca7))
- correct repository name and path in quick start instructions ([10da4ff](https://github.com/Ktesio/ktesio/commit/10da4ff))
- add test coverage and documentation currency principles (v1.1.0) ([c72c185](https://github.com/Ktesio/ktesio/commit/c72c185))

### Tests

- increase coverage for cli helpers (#7) ([7f29853](https://github.com/Ktesio/ktesio/commit/7f29853))

### CI

- publish only release asset files ([00e7fd3](https://github.com/Ktesio/ktesio/commit/00e7fd3))
- publish crate before release artifacts ([88438e5](https://github.com/Ktesio/ktesio/commit/88438e5))
- identify crates io release check ([dc2f96d](https://github.com/Ktesio/ktesio/commit/dc2f96d))
- use current intel macos release runner ([ad0e63d](https://github.com/Ktesio/ktesio/commit/ad0e63d))
- exempt dependabot prs from dco by author ([537742b](https://github.com/Ktesio/ktesio/commit/537742b))
- align dco checks with automation ([5682357](https://github.com/Ktesio/ktesio/commit/5682357))
- publish release artifacts to homebrew and crates (#6) ([d571bd5](https://github.com/Ktesio/ktesio/commit/d571bd5))

### Maintenance

- prepare 0.1.1 release ([285f059](https://github.com/Ktesio/ktesio/commit/285f059))
- rename project to ktesio (#10) ([d2cfa1f](https://github.com/Ktesio/ktesio/commit/d2cfa1f))
- bump cargo dependency group ([3ac0ab6](https://github.com/Ktesio/ktesio/commit/3ac0ab6))
- bump github actions group ([4a0ed6e](https://github.com/Ktesio/ktesio/commit/4a0ed6e))
- use canonical apache license text ([e5acc16](https://github.com/Ktesio/ktesio/commit/e5acc16))
- harden repository governance ([c1463f4](https://github.com/Ktesio/ktesio/commit/c1463f4))

### Other Changes

- Add license, homepage, repository, and readme to Cargo.toml ([d636953](https://github.com/Ktesio/ktesio/commit/d636953))
- apply code formatting and update Rust edition to 2024 ([32fbc59](https://github.com/Ktesio/ktesio/commit/32fbc59))
- speckit ([8d14960](https://github.com/Ktesio/ktesio/commit/8d14960))
- Initial commit from Specify template ([76d7354](https://github.com/Ktesio/ktesio/commit/76d7354))
