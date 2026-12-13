---
title: Release Notes
description: Generated release summaries, asset tables, checksums, and changes for published Hekma versions.
---

# Release Notes

Release notes are generated when a version tag is published.

The tag workflow updates the GitHub Release immediately and then opens a pull request that refreshes this file and the root `CHANGELOG.md`.

> **Shipped in v0.13.0 — v0.13.0, the terminal release (hekma 0.13.0, hekma-engine 0.13.0, hekma-host 0.2.0).** Hekma's terminal output now tells the state of the fleet at a glance: state words coloured by what they mean, with a mark beside each, one budget meter, tables that drop whole columns to fit, one card per `show`, errors that say why and what to do next, and help in groups. `hekma status`, `hekma events`, `hekma why` and `hekma doctor` answer the first questions, `hekma calls summary` and `hekma agent usage --since` sum usage, and the end of a Run id works wherever a Run id does. `hekma top` is a live, full-screen view of every open Run whose action keys ask first with the host's plan, locally or against a remote `hekma serve`. The Control API gains the reads behind it, additively on `/v0`. `hekma-engine` 0.13.0 is additive for hosts and `state.db` keeps its schema; `hekma-adapter-api` and `hekma-adapters-hermes` stay at 0.3.0.
>
> **Before you upgrade.** Human-readable output may change in a minor release; `--json` documents and exit codes do not, and a test pins `--json` stdout byte for byte across `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `HEKMA_THEME`, the locale and `COLUMNS`. A script that reads human text should check:
>
> - **Tables.** `hekma agent list` and `hekma ps` drop whole low-priority columns to fit the terminal instead of cutting cells, and a stderr note names what went; `--wide` shows every column. Headers are upper case, there is no rule line, and a title line counts the rows (`▸ Fleet  3 agents · 1 running · 2 registered`). In a pipe the tables still lay out to 80 columns, and the `ps` count line stays on stderr.
> - **Marks and meters.** Each state word carries a mark (`● running`, `‖ paused`, `✗ failed`, `○ registered`, `▴` for an Anomaly), with ASCII twins under `HEKMA_ASCII=1`, `TERM=dumb`, a non-UTF-8 locale or a Chinese, Japanese or Korean locale. A budget is one meter, `██████░░░░│   56%`, with `2900 left` or `over 400` beside it.
> - **Cards.** `agent show`, `run show`, `budget show`, `policy show`, `binding show`, `proxy show`, `run keys`, `run retention` and `run sweep` print one label/value card; `agent show` no longer prints the "Capabilities for" and "Runtime status" headings.
> - **The usage note.** The 280-character Usage Ledger note is gone; one line, `dollars are off: no Rate configured …`, shows in the human view only when no Rate is set.
> - **Errors.** An error is one block on stderr: `✗ error:`, then `why:`, `did you mean:` and `fix:` when they apply, and `code: hekma::agent::not_found · exit 3`. The codes are a stable surface listed in `docs/output.md`; the words around them may change.
> - **Help.** `hekma --help` lists the commands in groups, and `hekma agent send --help` shows the help instead of a usage error.
> - **Agent logs.** `hekma agent logs` prints `<at>  <stream>  <text>`, with the stream as `out`, `err` or `engine` (it was `[agent-out]`, `[agent-err]`, `[engine]`). Its `--json` NDJSON is unchanged.
> - **Verb lines.** `agent start`, `stop`, `pause`, `resume` and `drain` print one line naming the state left and the state now, and a verb on a Selector prints one summary and one row per Run. **The bare state word** (`running`, `stopped`, …) still ends stdout in this release and is removed in the next minor: read the new `--json` on `agent start`, `register`, `remove` and `send`, or the exit code.
> - **Colour.** With `--color auto`, `NO_COLOR` now beats `CLICOLOR_FORCE`, and an empty `CLICOLOR_FORCE` no longer forces colour. In `hekma agent send` and `hekma agent config set`, a text or value that is exactly `--color` or starts with `--color=` is read as the new global flag: put `--` before it to send it as text.
> - **The Control API.** Everything new is additive on `/v0` and marked "since 0.13.0": `features` on `GET /v0/version`, `?include=verbs,rate,latched` on the Run reads, `{"dry_run": true}` on the per-Run verbs, `GET /v0/calls/summary`, `GET /v0/runs/resolve` and `?kinds=` on `GET /v0/events`. `GET /v0/runs` (the `hekma ps --json` document) and `GET /v0/runs/{id}` are byte-identical unless a request asks with `?include=`. A `GET` with the new header `X-Hekma-Passive: 1` is not counted as host activity, and an open `GET /v0/events` stream now keeps an auto-started host up for at most 8 hours. A host older than 0.13.0 ignores `dry_run` and acts, so check `features` for `run-dry-run` first.
> - **Building from source.** `hekma top` is behind the `hekma` crate's default-on `top` feature (ratatui is its one new dependency); `cargo install hekma --no-default-features` builds the CLI without it.

> **Shipped in v0.13.0 — `hekma top` acts: pause, stop, hold, budget and more, each asking first with the host's plan; `hekma top --host` watches a remote host.** Lower-case action keys pause, resume, hold, release, drain, stop, reject, close and reroute a Run, `b` edits its own limits and Breach Action, and `e` its labels; a capital does nothing. Anything that ends, parks or breaches a Run, and any action on more than one Run, opens a dialog with the host's dry run for each Run, the CLI command that does the same, and `[y/N]` (only `y` confirms). On `y` the plan is asked again, and a Run or set that changed comes back as a new dialog. Resume, release and a label edit act at once when they reach only that Run, and leave an undo line. `space` marks Runs and `*` takes every Run the Selector matches (more than 1000 is refused). The first action with no host asks before it starts one. `hekma top --host <https-url> --bearer-secret NAME [--ca-cert FILE]` watches and acts on a remote Service Host over HTTPS, trusting the web roots and the given CA (`http://` only on loopback). The find box takes the end of a Run id. `--read-only` also turns every action key off and never starts a host. No `--json` document or exit code changes.

> **Shipped in v0.13.0 — `hekma top`, a live read-only view of the Fleet; `hekma events` notices a silent stream.** `hekma top [--selector] [--limit] [--read-only] [--mouse]` is a full-screen view of every open Run, attention first, with the budget meter, the 60-second burn rate, the live events, and tabs for the Fleet, Policies, calls and the Service Host (with how long open event streams keep an auto-started host up). `enter` opens a Run's budget, usage, events and its agent's log; `--read-only` hides the log. With a host it follows `GET /v0/events`; with none it reads the state directory read-only every 2 seconds, and it moves between the two as a host starts and stops. It needs a terminal on stdin and stdout and refuses under `CI` (exit `2`). `hekma events` now ends, exit `0`, when its stream sends nothing for 45 seconds (the host's keep-alive is every 15), instead of waiting for ever on a half-open connection.

> **Shipped in v0.13.0 — errors that say why and what next, help in groups, agent logs in columns, verb lines with both states, and `--json` on four agent verbs.** An error is one block on stderr with `why:`, `did you mean:`, `fix:` and its code and exit number; the 39 codes are listed in `docs/output.md` as a stable surface, and miette's unused `fancy` feature is dropped (15 crates leave the dependency tree). `hekma --help` lists commands in groups with a `Start here:` block, and `hekma agent send --help` works. `hekma agent logs` prints three columns and takes `--tail N` and `--stream out|err|engine`; a breach's engine line is marked `▴`, and `hekma agent start --follow` follows the output after the start. Lifecycle verbs print one line with both states (`○ registered → ● running`), and `--json` arrives on `hekma agent start`, `register`, `remove` and `send` (`schema_version: 1`). The bare state word stays in this release and goes in the next minor. Engine surface within `hekma-engine` 0.13.0: additive, `TransitionEvent::engine_line_text`.

> **Shipped in v0.13.0 — `hekma status`, `events`, `why` and `doctor`; `hekma calls summary`; `hekma agent usage --since`; the end of a Run id works wherever a Run id does.** `hekma status` is one screen on the state directory (host, proxy, Fleet, Runs that need you, and the update check's cache), never starting a host or touching the network. `hekma events` tails the running host's event stream, as lines or NDJSON records. `hekma why <agent|run-id>` prints the engine's explanation of a state: since when, its causes and the commands that would change it. `hekma doctor` checks the state directory, secret and key permissions, a stale or mismatched host, a pending migration, a missing Rate and the terminal. `hekma calls summary --by model|run|binding|day` sums the per-call records with their estimated cost, and `hekma agent usage <name> --since 24h` sums one agent's usage since a time. Every command that takes a Run id also takes its last 6 to 26 characters; one that ends several exits `2` and lists them. Each new `--json` document is at `schema_version: 1` and documented in `docs/output.md`. Engine surface within `hekma-engine` 0.13.0: additive, `owner_only_file_check_applies()`.

> **Shipped in v0.13.0 — the line-mode look: state marks, budget meters, tables that drop whole columns, one card per `show`, one usage note.** Each state word carries a mark with a one-column ASCII twin; one 17-column budget meter draws the tightest limit (yellow from 80%, red from 100%) in `agent list`, `ps`, `agent show` and `budget show`; `agent list` and `ps` drop whole columns to fit, with `--wide` for all of them and a count title, and print cards below 60 columns; every `show` prints one label/value card; and the Usage Ledger note shrinks to one conditional line. Every `--json` document and exit code is byte-identical under every look setting, and a test pins it. Engine surface within `hekma-engine` 0.13.0: additive, `BudgetView::limit_uses()`, `limit_uses_with()` and `tightest()`, with `LimitUse` and `ScopeUsage`.

> **Shipped in v0.13.0 — Control API additions for live views (hekma-engine 0.13.0, hekma-host 0.2.0).** Additive on `/v0`, Operator bearer only, marked "since 0.13.0" in `docs/control-api.md`, with `schema_version` still `1`: `GET /v0/version` lists `features`; `?include=verbs,rate,latched` on `GET /v0/runs` and `GET /v0/runs/{id}` adds each verb's availability with the host's own refusal, the 60-second burn rate projected to the tightest token limit, and when each latched breach latched; `{"dry_run": true}` on the per-Run verbs answers what the verb would do and changes nothing; `GET /v0/calls/summary` sums the per-call records; `GET /v0/runs/resolve?suffix=` finds Runs by the end of their id; `GET /v0/events?kinds=` filters at the stream. An open event stream keeps an auto-started host alive for at most 8 hours, and `GET /v0/host` reports it under `event_streams`. Engine surface within `hekma-engine` 0.13.0: additive, `Engine::run_verbs`, `plan_verb`, `run_rates`, `latched_since`, `resolve_run_suffix`, `calls_summary`, `usage_for_period` and `explain` (each with its blocking twin), `EngineEvent::kind` and `ENGINE_EVENT_KINDS`, and the types in `hekma_engine::domain::insight`.

> **Shipped in v0.13.0 — colour: state words coloured by meaning, `--color auto|always|never`, and palette roles with the site's shades behind `HEKMA_THEME=brand`.** `running` and `active` are green; `paused`, `held`, `silent`, `stale` and `best-effort` yellow; `failed` red; `registered`, `stopped`, `ended` and `unsupported` dim, in the terminal's own 16 colours by default. A global `--color auto|always|never` beats every environment variable; under `auto` the order is `NO_COLOR`, `CLICOLOR_FORCE`, `TERM=dumb` and `CLICOLOR=0`, then whether the stream is a colour terminal, decided for stdout and stderr apart, and clap's usage errors and help follow it. Every colour is one of six roles listed in `docs/output.md`; `HEKMA_THEME=brand` draws them in the Hekma site's shades (truecolour when `COLORTERM` says so, the nearest 256-colour index otherwise). `--json` and exit codes are untouched under every setting.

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

## v0.13.0

Comparison: [v0.12.0...v0.13.0](https://github.com/Ktesio/hekma/compare/v0.12.0...v0.13.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [hekma-v0.13.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [hekma-v0.13.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [hekma-v0.13.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [hekma-v0.13.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| Linux x64 (static musl) | `x86_64-unknown-linux-musl` | [hekma-v0.13.0-x86_64-unknown-linux-musl.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-unknown-linux-musl.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-x86_64-unknown-linux-musl.tar.gz.sha256) |
| All | checksums | [hekma-v0.13.0-checksums.txt](https://github.com/Ktesio/hekma/releases/download/v0.13.0/hekma-v0.13.0-checksums.txt) | - |

### Features

- actions with host plans and confirmations, budget editor, reroute, remote --host (#576) ([a2c3d2b](https://github.com/Ktesio/hekma/commit/a2c3d2b))
- actions with host plans and confirmations, budget editor, reroute, remote --host ([4236eff](https://github.com/Ktesio/hekma/commit/4236eff))
- hekma top, read-only: board, live host source over SSE, tabs, Run detail (#575) ([4cc40ac](https://github.com/Ktesio/hekma/commit/4cc40ac))
- structured errors, grouped help, richer agent logs, verb feedback and --json on agent start/register/remove/send (#574) ([3c5ef48](https://github.com/Ktesio/hekma/commit/3c5ef48))
- hekma top, read-only: board, live host source over SSE, tabs, Run detail ([f8fbcfc](https://github.com/Ktesio/hekma/commit/f8fbcfc))
- treat a silent event stream as a lost host after 45 s ([ec9ef84](https://github.com/Ktesio/hekma/commit/ec9ef84))
- hekma status, events, why, doctor, calls summary, agent usage --since, short run ids (#573) ([f23b468](https://github.com/Ktesio/hekma/commit/f23b468))
- structured errors, grouped help, richer agent logs, verb feedback and --json on agent start/register/remove/send ([4f6493e](https://github.com/Ktesio/hekma/commit/4f6493e))
- line-mode look — ui modules, state marks, budget meters, priority-drop tables, cards, one usage note (#572) ([a3a4a07](https://github.com/Ktesio/hekma/commit/a3a4a07))
- hekma status, events, why, doctor, calls summary, agent usage --since, short run ids ([02fce69](https://github.com/Ktesio/hekma/commit/02fce69))
- Control API additions for the terminal — version features, available verbs and dry runs, burn rate, calls summary, run lookup by suffix, event kinds, SSE keeps an auto-started host alive (#571) ([7d0c060](https://github.com/Ktesio/hekma/commit/7d0c060))
- narrow cards keep every figure, the Fleet total folds to ASCII, a look-invariance test ([e5ce270](https://github.com/Ktesio/hekma/commit/e5ce270))
- cards for policy, binding, proxy, run keys, retention and sweep ([eff214a](https://github.com/Ktesio/hekma/commit/eff214a))
- run show and budget show print one card ([4cf2f94](https://github.com/Ktesio/hekma/commit/4cf2f94))
- line-mode look — ui modules, state marks, meters, priority tables, cards ([eddcd32](https://github.com/Ktesio/hekma/commit/eddcd32))
- BudgetView::limit_uses() and tightest() for limit meters ([c948ee7](https://github.com/Ktesio/hekma/commit/c948ee7))
- features[], ?include=, verb dry runs, calls summary, runs resolve, events kinds, SSE holds the host ([3e4be90](https://github.com/Ktesio/hekma/commit/3e4be90))
- verbs, dry-run plans, burn rate, latch times, suffix lookup, calls summary, usage by period, explain ([22ef563](https://github.com/Ktesio/hekma/commit/22ef563))
- palette roles (ok/warn/bad/handle/quiet); 16-colour default; HEKMA_THEME=brand (#570) ([ed965e1](https://github.com/Ktesio/hekma/commit/ed965e1))
- palette roles (ok/warn/bad/handle/quiet); 16-colour default; HEKMA_THEME=brand ([2b6942f](https://github.com/Ktesio/hekma/commit/2b6942f))
- --color auto|always|never; colour decided per stream; TERM=dumb (#569) ([6021c6c](https://github.com/Ktesio/hekma/commit/6021c6c))
- --color auto|always|never; colour decided per stream; TERM=dumb ([7fd60f8](https://github.com/Ktesio/hekma/commit/7fd60f8))

### Fixes

- review fixes: no user@ in --host, sets re-checked on y, cancelled resume still reports, quit says marked Runs go one at a time, remote lost line says why ([c78d55c](https://github.com/Ktesio/hekma/commit/c78d55c))
- remote log pane says it is unavailable, remote header names the hekma build, dialogs wrap in full ([e6efd89](https://github.com/Ktesio/hekma/commit/e6efd89))
- reads are passive and bounded; a replaced stream stops ([c3dde47](https://github.com/Ktesio/hekma/commit/c3dde47))
- list hekma top in the help's "See what happens" group ([9b954f5](https://github.com/Ktesio/hekma/commit/9b954f5))
- put an event's detail on its own line when the pane is narrow ([fcdddbc](https://github.com/Ktesio/hekma/commit/fcdddbc))
- call the board card's record time "changed", not "last seen" ([00a7668](https://github.com/Ktesio/hekma/commit/00a7668))
- wrap the empty events pane and stop padding the detail's status ([3e73f7d](https://github.com/Ktesio/hekma/commit/3e73f7d))
- keep a space between a long limit name and its meter ([5f714f4](https://github.com/Ktesio/hekma/commit/5f714f4))
- the waiting line shows a bound only when the command sets it ([754103f](https://github.com/Ktesio/hekma/commit/754103f))
- doctor is no longer a retired top-level name; review fixes ([9b694f1](https://github.com/Ktesio/hekma/commit/9b694f1))
- events puts the kind before the subject and words its cursor refusals itself; doctor says a fix once; evidence for the read commands ([b857f26](https://github.com/Ktesio/hekma/commit/b857f26))
- budget show never calls a set ceiling "no limit" ([7317246](https://github.com/Ktesio/hekma/commit/7317246))
- ASCII cells and card values fold their separators; reconcile's ✓ follows the look ([a3d5e1b](https://github.com/Ktesio/hekma/commit/a3d5e1b))
- parse the dry_run flag with the verbs' one body reader ([b079999](https://github.com/Ktesio/hekma/commit/b079999))
- the ps count line folds to ASCII with the rest ([b63418c](https://github.com/Ktesio/hekma/commit/b63418c))
- nothing in a narrow card or title runs past the width ([a2d2a60](https://github.com/Ktesio/hekma/commit/a2d2a60))
- read the verb bodies' dry_run flag through a typed shape ([aa26454](https://github.com/Ktesio/hekma/commit/aa26454))
- review fixes for the live-view additions ([9a27b62](https://github.com/Ktesio/hekma/commit/9a27b62))
- offer reroute before its route is chosen in verbs and dry runs ([50d091a](https://github.com/Ktesio/hekma/commit/50d091a))
- document --color in agent config set; pin COLUMNS in colour tests ([2fe7234](https://github.com/Ktesio/hekma/commit/2fe7234))
- colour lifecycle states, Run statuses and capability levels (#568) ([6fd5fca](https://github.com/Ktesio/hekma/commit/6fd5fca))
- colour lifecycle states, Run statuses and capability levels ([4557f31](https://github.com/Ktesio/hekma/commit/4557f31))
- keep the generated release body under GitHub's 125,000-character cap (#566) ([1cd91c8](https://github.com/Ktesio/hekma/commit/1cd91c8))
- keep the generated release body under GitHub's 125,000-character cap ([8958c97](https://github.com/Ktesio/hekma/commit/8958c97))

### Documentation

- v0.13.0 step-5 docs flip — published crates, shipped banners, steps 1–4 recorded (#578) ([a30f6e9](https://github.com/Ktesio/hekma/commit/a30f6e9))
- v0.13.0 flip review fixes — 'shipped it', the summary banner, 'go above', why banners stay ([a88124e](https://github.com/Ktesio/hekma/commit/a88124e))
- v0.13.0 step-5 docs flip — published crates, shipped banners, steps 1–4 recorded ([f8bc300](https://github.com/Ktesio/hekma/commit/f8bc300))
- drop a stray 'and' from the page description ([fe07a39](https://github.com/Ktesio/hekma/commit/fe07a39))
- the page description says hekma top shipped in 0.13.0 ([bf6f87a](https://github.com/Ktesio/hekma/commit/bf6f87a))
- v0.13.0 release surface — release banner, Before you upgrade, 0.13.0 is the current release ([df37358](https://github.com/Ktesio/hekma/commit/df37358))
- hekma top actions and remote host captures, light and dark ([ed51c10](https://github.com/Ktesio/hekma/commit/ed51c10))
- actions, the ask-first rule, the key map and --host; remote URL tests ([7780dae](https://github.com/Ktesio/hekma/commit/7780dae))
- real-terminal captures of hekma top, light and dark ([5f9edd0](https://github.com/Ktesio/hekma/commit/5f9edd0))
- hekma top page, commands, README, CHANGELOG; events' silent-stream note ([3b2aa70](https://github.com/Ktesio/hekma/commit/3b2aa70))
- error block and its stable codes, verb lines, agent logs columns; CHANGELOG, intent and evidence ([16a7e87](https://github.com/Ktesio/hekma/commit/16a7e87))
- status, events, why, doctor, calls summary, usage --since and short Run ids; their JSON documents; changelog ([e3c9850](https://github.com/Ktesio/hekma/commit/e3c9850))
- reflow the ps --help paragraph to its 76-column measure ([33337a9](https://github.com/Ktesio/hekma/commit/33337a9))
- line-mode look before and after, 80/120 columns, light and dark, 40-column cards, ASCII ([151d8d1](https://github.com/Ktesio/hekma/commit/151d8d1))
- marks, the meter, priority tables and cards; CHANGELOG entry ([a6d2328](https://github.com/Ktesio/hekma/commit/a6d2328))
- the 0.13.0 live-view additions; CHANGELOG and intent ([11d8fbd](https://github.com/Ktesio/hekma/commit/11d8fbd))
- colour means a state or something you can type ([8cca7c6](https://github.com/Ktesio/hekma/commit/8cca7c6))
- name agent register's capability levels among the coloured cells ([fb2d8e8](https://github.com/Ktesio/hekma/commit/fb2d8e8))
- terminal visual language and hekma top architecture (#567) ([94d9143](https://github.com/Ktesio/hekma/commit/94d9143))
- align the terminal goal and decisions with their sources ([20c7d4f](https://github.com/Ktesio/hekma/commit/20c7d4f))
- terminal visual language and hekma top architecture ([1196443](https://github.com/Ktesio/hekma/commit/1196443))
- update release notes for v0.12.0 (#565) ([1e5167f](https://github.com/Ktesio/hekma/commit/1e5167f))
- update release notes for v0.12.0 ([9db96d1](https://github.com/Ktesio/hekma/commit/9db96d1))

### Tests

- cover the action threads, the action rules, the editors and --host flags (coverage gate) ([ab54242](https://github.com/Ktesio/hekma/commit/ab54242))
- the error headline hangs nine columns, under its text ([494eef4](https://github.com/Ktesio/hekma/commit/494eef4))
- the colour test compares with the grouped help ([93ee582](https://github.com/Ktesio/hekma/commit/93ee582))
- a single planned refusal is said once in the label and budget pins; verb names in pause and drain pins ([734fdcc](https://github.com/Ktesio/hekma/commit/734fdcc))
- pin send parsing, verb documents, log cuts, breach marking and set rows ([c580a56](https://github.com/Ktesio/hekma/commit/c580a56))
- an engine failure on the event stream keeps its own exit class ([20b4238](https://github.com/Ktesio/hekma/commit/20b4238))
- the read commands against seeded state and a real host; why names a suffix that matches nothing ([265c628](https://github.com/Ktesio/hekma/commit/265c628))
- the facade audit covers the engine's submodules ([32a376a](https://github.com/Ktesio/hekma/commit/32a376a))
- pin the cards and priority tables in the integration tests ([dbde67f](https://github.com/Ktesio/hekma/commit/dbde67f))
- name the look tuple in the invariance test ([7076911](https://github.com/Ktesio/hekma/commit/7076911))

### Maintenance

- prepare v0.13.0 — the terminal release; engine 0.13.0, host 0.2.0 (#577) ([c52d12b](https://github.com/Ktesio/hekma/commit/c52d12b))
- v0.13.0 release intent and versions decision; the terminal goal and story 21.7 done, attach split out ([6d5740c](https://github.com/Ktesio/hekma/commit/6d5740c))
- bump hekma to 0.13.0, hekma-engine to 0.13.0 and hekma-host to 0.2.0 ([ed3f77d](https://github.com/Ktesio/hekma/commit/ed3f77d))
- hekma top read-only intent (C5); story 21.7 in progress ([6e7bae0](https://github.com/Ktesio/hekma/commit/6e7bae0))
- record the line-mode look intent (int-115qb4) ([2d518ed](https://github.com/Ktesio/hekma/commit/2d518ed))

### Other Changes

- ratatui behind the default-on top feature, with features and musl CI legs ([bee9d26](https://github.com/Ktesio/hekma/commit/bee9d26))

## v0.12.0

Comparison: [v0.11.0...v0.12.0](https://github.com/Ktesio/hekma/compare/v0.11.0...v0.12.0)

| Platform | Target | Archive | Checksum |
|----------|--------|---------|----------|
| macOS Intel | `x86_64-apple-darwin` | [hekma-v0.12.0-x86_64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | `aarch64-apple-darwin` | [hekma-v0.12.0-aarch64-apple-darwin.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-aarch64-apple-darwin.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-aarch64-apple-darwin.tar.gz.sha256) |
| Windows x64 | `x86_64-pc-windows-msvc` | [hekma-v0.12.0-x86_64-pc-windows-msvc.zip](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-pc-windows-msvc.zip) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | `x86_64-unknown-linux-gnu` | [hekma-v0.12.0-x86_64-unknown-linux-gnu.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-unknown-linux-gnu.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| Linux x64 (static musl) | `x86_64-unknown-linux-musl` | [hekma-v0.12.0-x86_64-unknown-linux-musl.tar.gz](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-unknown-linux-musl.tar.gz) | [sha256](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-x86_64-unknown-linux-musl.tar.gz.sha256) |
| All | checksums | [hekma-v0.12.0-checksums.txt](https://github.com/Ktesio/hekma/releases/download/v0.12.0/hekma-v0.12.0-checksums.txt) | - |

### Features

- the sweep reads wire Runs by default, operator-set windows and scope, a going-silent Anomaly ([64f957c](https://github.com/Ktesio/hekma/commit/64f957c))
- the receiver reads the cumulative histogram form of gen_ai.client.token_usage ([c07994c](https://github.com/Ktesio/hekma/commit/c07994c))
- crash recovery and registry completeness (#450) ([1658a65](https://github.com/Ktesio/hekma/commit/1658a65))
- Handoff Mode and in-place upgrades, a preview (#449) ([4b871c1](https://github.com/Ktesio/hekma/commit/4b871c1))
- bypass detection in the Shim, a preview (schema v28) (#448) ([ecc76ea](https://github.com/Ktesio/hekma/commit/ecc76ea))
- one Shim per supervised process — shim-rpc v1, and agents in their own Shim on Unix, opt-in (#447) ([ef2658f](https://github.com/Ktesio/hekma/commit/ef2658f))
- reconciliation — a Run's confirmed usage beside its estimate, with the drift (#446) ([a524b1c](https://github.com/Ktesio/hekma/commit/a524b1c))
- the scale substrate, part 1 — retention and compaction, the delta-log snapshot, the Run-scale ladder, AD-18 steps 0 and 1 (#445) ([9033728](https://github.com/Ktesio/hekma/commit/9033728))
- inbound OTLP — observed Runs from their own telemetry (23-3) (#408) ([5495837](https://github.com/Ktesio/hekma/commit/5495837))
- announce and Leases — Runs for clients Hekma did not start (23-2) (#407) ([c1560ee](https://github.com/Ktesio/hekma/commit/c1560ee))
- Scent-Check Modes act at the metering proxy (22-3) (#406) ([1dc4f68](https://github.com/Ktesio/hekma/commit/1dc4f68))
- key custody, a preview — the Run Key in the API-key slot (22-2) (#405) ([b347bfb](https://github.com/Ktesio/hekma/commit/b347bfb))
- per-call records for Hosts — hekma calls and /v0/calls (19-4) (#403) ([f8477a6](https://github.com/Ktesio/hekma/commit/f8477a6))
- the shared Metering Proxy and endpoint bindings (23-1) (#402) ([72193d9](https://github.com/Ktesio/hekma/commit/72193d9))
- Run Keys — minting, hashing, refresh and revocation (22-1) (#400) ([6a1bed6](https://github.com/Ktesio/hekma/commit/6a1bed6))
- selectors on every verb, Run-grain verbs and hekma budget (21-6) (#399) ([98379b0](https://github.com/Ktesio/hekma/commit/98379b0))
- hekma ps, the Run listing (21-5) (#398) ([ceb7efc](https://github.com/Ktesio/hekma/commit/ceb7efc))
- Policies, the default Policy and the warn default (21-3) (#396) ([6949d21](https://github.com/Ktesio/hekma/commit/6949d21))
- GET /v0/host carries this start's recovery summary ([96b8b7a](https://github.com/Ktesio/hekma/commit/96b8b7a))
- one recovery event sums up each host start's reconcile ([916f1a0](https://github.com/Ktesio/hekma/commit/916f1a0))
- a row a dead host left `starting` is settled at adoption (phase 3) ([4fd2476](https://github.com/Ktesio/hekma/commit/4fd2476))
- after a crash, the next host does what the dead one asked (phase 1) ([54159c3](https://github.com/Ktesio/hekma/commit/54159c3))
- a host that is its container's PID 1 reports Handoff Mode unsafe ([d769241](https://github.com/Ktesio/hekma/commit/d769241))
- check launchd's AbandonProcessGroup for Handoff Mode ([e933ecc](https://github.com/Ktesio/hekma/commit/e933ecc))
- hekma self-update moves the running host onto the new binary (phase 4) ([29d344e](https://github.com/Ktesio/hekma/commit/29d344e))
- the service-manager check and GET /v0/host (phase 3) ([a642f30](https://github.com/Ktesio/hekma/commit/a642f30))
- in-place upgrades on Unix — hekma serve --upgrade hands the host over without a refused connection (phase 2) ([16f5d36](https://github.com/Ktesio/hekma/commit/16f5d36))
- Handoff Mode, a preview — a stopping host releases Shim-held agents (phase 1) ([b7e81dc](https://github.com/Ktesio/hekma/commit/b7e81dc))
- bypass detection in the Shim, a preview ([ad6ac8b](https://github.com/Ktesio/hekma/commit/ad6ac8b))
- the Shim wired in — agents launched through their own Shim on Unix, opt-in (phase 2) ([0da7720](https://github.com/Ktesio/hekma/commit/0da7720))
- reconciliation — a Run's confirmed usage beside its estimate, with the drift ([e28c4f6](https://github.com/Ktesio/hekma/commit/e28c4f6))
- the Shim library — shim-rpc v1, the host key and derived secret, the single-controller server, the Unix transport, hidden `hekma shim` (phase 1 of 2) ([686ef74](https://github.com/Ktesio/hekma/commit/686ef74))
- AD-18 Step 1 — the engine locks time their holds per call site; the isolation bound tightens to 6 s (phase 4b) ([9d97e99](https://github.com/Ktesio/hekma/commit/9d97e99))
- the Run-scale ladder and the two scale costs it found (phase 3 of 4) ([b40711b](https://github.com/Ktesio/hekma/commit/b40711b))
- the delta-log Run snapshot — a publish copies only its changes (phase 2 of 4) ([4b10a63](https://github.com/Ktesio/hekma/commit/4b10a63))
- retention and compaction, daily calls files, hekma run retention (phase 1 of 3) ([30b5c59](https://github.com/Ktesio/hekma/commit/30b5c59))
- otlp-metrics v2 — depth, Policy and allow-listed labels, exemplars, https collectors ([57daf78](https://github.com/Ktesio/hekma/commit/57daf78))
- the metering proxy beyond loopback, over TLS and a credential ([124d7b4](https://github.com/Ktesio/hekma/commit/124d7b4))
- the identity-header switch and Hekma in front of a gateway ([27c5369](https://github.com/Ktesio/hekma/commit/27c5369))
- hekma hold, release, reroute and reject; held calls on ps ([db7963a](https://github.com/Ktesio/hekma/commit/db7963a))
- wire-depth pause and stop, the verb table, and the hold-family routes ([c3d25d8](https://github.com/Ktesio/hekma/commit/c3d25d8))
- hold, reroute and reject at the metering proxy ([2a16fe9](https://github.com/Ktesio/hekma/commit/2a16fe9))
- POST /v1/metrics — the OTLP/HTTP+JSON intake ([578bab8](https://github.com/Ktesio/hekma/commit/578bab8))
- inbound telemetry — observed Runs from cumulative token counts ([e06faf8](https://github.com/Ktesio/hekma/commit/e06faf8))
- the x-hekma-announce header channel ([83478ba](https://github.com/Ktesio/hekma/commit/83478ba))
- announce endpoint, heartbeat and the announcer's close ([1197cf5](https://github.com/Ktesio/hekma/commit/1197cf5))
- Leases, last activity and the silent sweep (schema v20) ([9ff7ad1](https://github.com/Ktesio/hekma/commit/9ff7ad1))
- --scent-check on policies, governance cases, tests, docs and release notes ([2130253](https://github.com/Ktesio/hekma/commit/2130253))
- Scent-Check Modes act at the proxy — shadow marks, enforce refuses, a Caller may tighten; scent-unavailable removed ([791101e](https://github.com/Ktesio/hekma/commit/791101e))
- Gemini and Azure key headers, label-boundary host match, start-path and swap tests, docs ([db2efdc](https://github.com/Ktesio/hekma/commit/db2efdc))
- custody on run show and in the hekma ps table; CustodyView exported ([41e7232](https://github.com/Ktesio/hekma/commit/41e7232))
- the secret_revealed event, recorded through the Service Host before config get --reveal prints a custodied key ([30143c8](https://github.com/Ktesio/hekma/commit/30143c8))
- eligibility-gated swap, binding custody, byte-safe redaction, the guard flags and host memory hardening ([8021798](https://github.com/Ktesio/hekma/commit/8021798))
- the provider.* config keys, the custody pinning domain and the [custody.NAME] secrets table ([8425269](https://github.com/Ktesio/hekma/commit/8425269))
- hekma calls list and show, read-only, with the next-page command (19-4) ([f30db0d](https://github.com/Ktesio/hekma/commit/f30db0d))
- GET /v0/calls and GET /v0/calls/{call_id}, operator-only, with typed refusals (19-4) ([6e5760b](https://github.com/Ktesio/hekma/commit/6e5760b))
- the per-call read surface over the calls store ([3fba29e](https://github.com/Ktesio/hekma/commit/3fba29e))
- retire the per-instance listener — supervisor proxy wiring, the legacy root route, foreign-commit reload and the binding facade (23-1) ([ad62a93](https://github.com/Ktesio/hekma/commit/ad62a93))
- the shared Metering Proxy — identification, proxy-wire v1, the call state machine and the record pump (23-1) ([8894c9f](https://github.com/Ktesio/hekma/commit/8894c9f))
- wire Run creation, block at every wire depth, and the proxied close job (23-1) ([b30701c](https://github.com/Ktesio/hekma/commit/b30701c))
- Operator endpoint bindings — validation, store, writer jobs and the binding event (23-1) ([81dbd2d](https://github.com/Ktesio/hekma/commit/81dbd2d))
- the snapshot carries dispositions, upstreams, identities, bindings and recently revoked keys (23-1) ([bc0823b](https://github.com/Ktesio/hekma/commit/bc0823b))
- the per-call records store, attached to the writer, with open-time orphan closure (23-1) ([50f07ef](https://github.com/Ktesio/hekma/commit/50f07ef))
- schema v18 for the shared proxy, optional usage and breach instances (23-1) ([cc561c2](https://github.com/Ktesio/hekma/commit/cc561c2))
- Run Keys — minting, hashing, refresh and revocation (22-1) ([89900a4](https://github.com/Ktesio/hekma/commit/89900a4))
- governance vectors 1.4.0 — the rearm case kind and the re-arm rule (21-6) ([ed793c0](https://github.com/Ktesio/hekma/commit/ed793c0))
- Selector set tokens, the set-form verb routes, hekma budget and the shared fan-out (21-6) ([11db0e2](https://github.com/Ktesio/hekma/commit/11db0e2))
- Run-level limits, the budget job and the Run-grain verbs; the re-arm promoted (21-6) ([c333b51](https://github.com/Ktesio/hekma/commit/c333b51))
- the --ps-seed Run-scale scenario + the ps docs (21-5) ([af37f07](https://github.com/Ktesio/hekma/commit/af37f07))
- GET /v0/runs + SSE ids/selector/resume, hekma ps (21-5) ([15ba5cf](https://github.com/Ktesio/hekma/commit/15ba5cf))
- Engine::list_runs + subscribe_sequenced, the seq-carrying bus (21-5) ([a97caf6](https://github.com/Ktesio/hekma/commit/a97caf6))
- schema v16 + the listing's store reads (21-5) ([65eb1de](https://github.com/Ktesio/hekma/commit/65eb1de))
- the Run listing domain — views, cursor codec, headroom (21-5) ([705d765](https://github.com/Ktesio/hekma/commit/705d765))
- bound labels — hekma label (21-9) (#391) ([0ba9d4b](https://github.com/Ktesio/hekma/commit/0ba9d4b))
- the kept-on-pause note surfaces, the policy docs land (21-3) ([29fd874](https://github.com/Ktesio/hekma/commit/29fd874))
- vectors 1.3.0 — the policy case kind (21-3) ([2c117a7](https://github.com/Ktesio/hekma/commit/2c117a7))
- /v0/policies and hekma policy (21-3) ([c96ec52](https://github.com/Ktesio/hekma/commit/c96ec52))
- the Policy facade — create, change, delete, list and show (21-3) ([f5765d8](https://github.com/Ktesio/hekma/commit/f5765d8))
- Runs as first-class entities (21-2) (#376) ([7212e9d](https://github.com/Ktesio/hekma/commit/7212e9d))
- bound labels — hekma label (21-9) ([561dad1](https://github.com/Ktesio/hekma/commit/561dad1))
- one data-path owner — the CLI routes through a local Service Host (21-4) (#378) ([d30bbd6](https://github.com/Ktesio/hekma/commit/d30bbd6))
- one data-path owner — the CLI routes through a local Service Host (21-4) ([8a7f156](https://github.com/Ktesio/hekma/commit/8a7f156))
- Runs as first-class entities (21-2) ([771b36d](https://github.com/Ktesio/hekma/commit/771b36d))
- one store writer and Run-scale storage (21-1) (#362) ([026c074](https://github.com/Ktesio/hekma/commit/026c074))
- surface the subject's captured agent-log tail when a section fails (#365) ([420ec18](https://github.com/Ktesio/hekma/commit/420ec18))
- surface the subject's captured agent-log tail when a section fails ([70fa09e](https://github.com/Ktesio/hekma/commit/70fa09e))
- one store writer and Run-scale storage (21-1) ([b970498](https://github.com/Ktesio/hekma/commit/b970498))
- the wire fence — a `block` Breach Action (19-2) (#358) ([03dadcc](https://github.com/Ktesio/hekma/commit/03dadcc))
- the wire fence — a `block` Breach Action (19-2) ([55a20ad](https://github.com/Ktesio/hekma/commit/55a20ad))
- OTLP telemetry export (AD-21) + restore the 95% coverage gate (20-1) (#346) ([11511f5](https://github.com/Ktesio/hekma/commit/11511f5))
- OTLP telemetry export (AD-21) + restore the 95% coverage gate (20-1) ([a95ea65](https://github.com/Ktesio/hekma/commit/a95ea65))
- governance conformance vectors — the portable decision artifact (19-1) (#334) ([63eeb46](https://github.com/Ktesio/hekma/commit/63eeb46))
- the service-mode gateway reference manifest and four TCK sections (18-5) (#342) ([2f6f8bf](https://github.com/Ktesio/hekma/commit/2f6f8bf))
- the agents-in-CI recipe + dogfood lane (20-2) (#341) ([69dd284](https://github.com/Ktesio/hekma/commit/69dd284))
- the agents-in-CI recipe + dogfood lane (20-2) ([4a5b6a0](https://github.com/Ktesio/hekma/commit/4a5b6a0))
- the adapter gallery — ten entries, honesty tables, CI-validated manifests (20-3) (#340) ([dcf1100](https://github.com/Ktesio/hekma/commit/dcf1100))
- the service-mode gateway reference manifest and four TCK sections (18-5) ([04379e2](https://github.com/Ktesio/hekma/commit/04379e2))
- the adapter gallery — ten entries, honesty tables, CI-validated manifests (20-3) ([84f099b](https://github.com/Ktesio/hekma/commit/84f099b))
- cooperative pause commands and the drain verb (18-4) (#339) ([a4058f4](https://github.com/Ktesio/hekma/commit/a4058f4))
- declared exit-code classes and the stable-window reset (18-3) (#338) ([ebfa540](https://github.com/Ktesio/hekma/commit/ebfa540))
- declared liveness and the unresponsive failure (18-2) (#336) ([d869ef8](https://github.com/Ktesio/hekma/commit/d869ef8))
- readiness probes gate starting→running (18-1) (#335) ([d6ba76e](https://github.com/Ktesio/hekma/commit/d6ba76e))
- arbitrate concurrent adoptions with a spawn-record lease (#333) ([7fb72ea](https://github.com/Ktesio/hekma/commit/7fb72ea))
- engine-owned shutdown drain — the Engine::shutdown facade (#332) ([b9d9111](https://github.com/Ktesio/hekma/commit/b9d9111))
- cooperative pause commands and the drain verb (18-4) ([8887b8e](https://github.com/Ktesio/hekma/commit/8887b8e))
- declared exit-code classes and the stable-window reset (18-3) ([17d3c93](https://github.com/Ktesio/hekma/commit/17d3c93))
- declared liveness and the unresponsive failure (18-2) ([3f12320](https://github.com/Ktesio/hekma/commit/3f12320))
- readiness probes gate starting→running (18-1) ([a1f1cdf](https://github.com/Ktesio/hekma/commit/a1f1cdf))
- arbitrate concurrent adoptions with a spawn-record lease ([ff5c9e2](https://github.com/Ktesio/hekma/commit/ff5c9e2))
- governance conformance vectors — the portable decision artifact (19-1) ([a1fa7e4](https://github.com/Ktesio/hekma/commit/a1fa7e4))
- engine-owned shutdown drain — the Engine::shutdown facade ([a5783eb](https://github.com/Ktesio/hekma/commit/a5783eb))
- static Linux artifacts + the container supervisor recipe (17-5) (#314) ([9f385c0](https://github.com/Ktesio/hekma/commit/9f385c0))
- export for ephemeral hosts — the global event journal + log capture modes (17-4) (#313) ([922beb2](https://github.com/Ktesio/hekma/commit/922beb2))
- control api v0 — the host's local HTTP/JSON surface (17-3) (#312) ([082dad6](https://github.com/Ktesio/hekma/commit/082dad6))
- hekma serve — the long-running host (17-2) (#311) ([09be713](https://github.com/Ktesio/hekma/commit/09be713))
- static Linux artifacts + the container supervisor recipe (17-5) ([38704f7](https://github.com/Ktesio/hekma/commit/38704f7))
- export for ephemeral hosts — the global event journal + log capture modes (17-4) ([c8f8300](https://github.com/Ktesio/hekma/commit/c8f8300))
- control api v0 — the host's local HTTP/JSON surface (17-3) ([552bee3](https://github.com/Ktesio/hekma/commit/552bee3))
- hekma serve — the long-running host (17-2) ([cd10dff](https://github.com/Ktesio/hekma/commit/cd10dff))
- prime the follow's raw fallback with a bounded backlog (spec 16-2) (#298) ([1dbea23](https://github.com/Ktesio/hekma/commit/1dbea23))

### Fixes

- list the musl archive once instead of piping tar into grep -q (#564) ([65a8a4f](https://github.com/Ktesio/hekma/commit/65a8a4f))
- list the musl archive once instead of piping tar into grep -q ([ba2ce31](https://github.com/Ktesio/hekma/commit/ba2ce31))
- apply the adversarial re-check of the hekma-host and docs changes ([ae8d061](https://github.com/Ktesio/hekma/commit/ae8d061))
- apply the adversarial release-surface pass ([3f7c59b](https://github.com/Ktesio/hekma/commit/3f7c59b))
- apply the primary release-surface review ([4f33f58](https://github.com/Ktesio/hekma/commit/4f33f58))
- a set resume or release lifts a child held only by a Run the same set lifts (#554) ([2e33f37](https://github.com/Ktesio/hekma/commit/2e33f37))
- a resumed agent's answer says an Operator hold on its Run still parks its calls (#555) ([a4a61dd](https://github.com/Ktesio/hekma/commit/a4a61dd))
- the reroute-off and release qualifier, reroute --off's words and the dispositions doc comments say what is true (#557) ([a9cb607](https://github.com/Ktesio/hekma/commit/a9cb607))
- a lifecycle verb on a keyed Run with no wire path is refused with the true reason (#556) ([82a992a](https://github.com/Ktesio/hekma/commit/82a992a))
- a Run freed with its agent shows the agent, and a dry-run refusal says release where the set already resumes the agent ([76ccb5f](https://github.com/Ktesio/hekma/commit/76ccb5f))
- the set's qualifier re-read refuses an ended Run, and the reroute note says "is set to send them" ([3b06c6f](https://github.com/Ktesio/hekma/commit/3b06c6f))
- the resume's "refused, not parked" case names a reject or a block breach only ([f82a2f9](https://github.com/Ktesio/hekma/commit/f82a2f9))
- a set's re-worded qualifier skips the release refusal, and the docs say a wire-path Run can carry one ([6b95bf1](https://github.com/Ktesio/hekma/commit/6b95bf1))
- a refused child of a set names the Run that holds it after the set, not one the set lifted ([62e4b17](https://github.com/Ktesio/hekma/commit/62e4b17))
- name every hold and the reroute above in the release and reroute-off answers ([9cd5b68](https://github.com/Ktesio/hekma/commit/9cd5b68))
- a held Run nothing above holds is told to release it, also after its key was revoked ([71d77a5](https://github.com/Ktesio/hekma/commit/71d77a5))
- a set lifts a child only when it lifts every Run that holds it, and a Run with no wire path is resumed with its agent ([1d95312](https://github.com/Ktesio/hekma/commit/1d95312))
- a resume words only calls that are parked, and a refused resume names the hold ([f8f019d](https://github.com/Ktesio/hekma/commit/f8f019d))
- a held keyed Run is told to release it, a keyless parent of a keyed Run to hold it ([108d249](https://github.com/Ktesio/hekma/commit/108d249))
- the reroute-off and release qualifier, reroute --off's words and the dispositions doc comments say what is true ([b3df2be](https://github.com/Ktesio/hekma/commit/b3df2be))
- a lifecycle verb on a keyed Run with no wire path is refused with the true reason ([382ae86](https://github.com/Ktesio/hekma/commit/382ae86))
- a resumed agent's answer says an Operator hold on its Run still parks its calls ([3cb8ea2](https://github.com/Ktesio/hekma/commit/3cb8ea2))
- a set resume or release lifts a child held only by a Run the same set lifts ([a4eed1b](https://github.com/Ktesio/hekma/commit/a4eed1b))
- a set resume or release says what still parks a Run after the whole set acted (#551) ([dbe434c](https://github.com/Ktesio/hekma/commit/dbe434c))
- a release on an observed Run calls its Lease a heartbeat, and a keyless Run is not told a parked call used its key (#549) ([655b435](https://github.com/Ktesio/hekma/commit/655b435))
- an answer that names neither calls nor agent is not worded from the snapshot ([df1e36a](https://github.com/Ktesio/hekma/commit/df1e36a))
- a set resume or release says what still parks a Run after the whole set acted ([e414585](https://github.com/Ktesio/hekma/commit/e414585))
- the review's wording fixes to the release qualifier ([1156cee](https://github.com/Ktesio/hekma/commit/1156cee))
- a release on an observed Run calls its Lease a heartbeat, and a keyless Run is not told a parked call used its key ([2fda3e5](https://github.com/Ktesio/hekma/commit/2fda3e5))
- an observed Run's refusal does not claim it has no Lease, and the way out names the verb (#547) ([46e11f9](https://github.com/Ktesio/hekma/commit/46e11f9))
- a refused hold of one Run prints the results document under --json (#546) ([7f20e26](https://github.com/Ktesio/hekma/commit/7f20e26))
- a hold-family set answers held, released, rejected and rerouted (#545) ([fec26ff](https://github.com/Ktesio/hekma/commit/fec26ff))
- an observed Run's refusal does not claim it has no Lease, and the way out names the verb ([044451a](https://github.com/Ktesio/hekma/commit/044451a))
- a refused hold of one Run prints the results document under --json ([9f02b27](https://github.com/Ktesio/hekma/commit/9f02b27))
- a hold-family set answers held, released, rejected and rerouted ([790563c](https://github.com/Ktesio/hekma/commit/790563c))
- stop and drain of a Run with no process record stopped and drained, not closed (#542) ([b330e7e](https://github.com/Ktesio/hekma/commit/b330e7e))
- the sweep records idle, not lease-expired, for a Run with no Lease (#541) ([89208a2](https://github.com/Ktesio/hekma/commit/89208a2))
- a Selector verb over Runs with no process says it acted on their model calls (#540) ([fd47df1](https://github.com/Ktesio/hekma/commit/fd47df1))
- plan, reject and end a stopped or drained Run in one writer job ([6e0babc](https://github.com/Ktesio/hekma/commit/6e0babc))
- claim a running process only for a running agent ([9be94ea](https://github.com/Ktesio/hekma/commit/9be94ea))
- end a Run stopped or drained by its Operator with that cause, not closed ([029dffc](https://github.com/Ktesio/hekma/commit/029dffc))
- a Selector verb over Runs with no process says it acted on their model calls ([631b321](https://github.com/Ktesio/hekma/commit/631b321))
- mark a quiet Run that holds no Lease with cause idle, not lease-expired ([2dabaca](https://github.com/Ktesio/hekma/commit/2dabaca))
- hold, release, reject and reroute work on any Run whose calls reach the proxy (#537) ([46b1cb3](https://github.com/Ktesio/hekma/commit/46b1cb3))
- a refused resume of a running agent says what parks its calls (#536) ([2edb2d1](https://github.com/Ktesio/hekma/commit/2edb2d1))
- hekma budget set --dry-run shows what a Run with no agent would breach (#535) ([e971ccc](https://github.com/Ktesio/hekma/commit/e971ccc))
- verifier fixes for holding a Run reached only by its Run Key ([9c9f3ef](https://github.com/Ktesio/hekma/commit/9c9f3ef))
- review fixes for holding a Run reached only by its Run Key ([15e7771](https://github.com/Ktesio/hekma/commit/15e7771))
- the budget dry run notes a host of another version, and its tests can fail ([ca6280d](https://github.com/Ktesio/hekma/commit/ca6280d))
- a refused resume names what lifts the parking latch, by latch state ([9ac534b](https://github.com/Ktesio/hekma/commit/9ac534b))
- the budget dry run asks a failing host once, and words its notes truthfully ([8d567f6](https://github.com/Ktesio/hekma/commit/8d567f6))
- hold, release, reject and reroute act on any Run whose calls reach the proxy ([308c636](https://github.com/Ktesio/hekma/commit/308c636))
- a refused resume of a running agent says what its budget pause parks ([267b4c0](https://github.com/Ktesio/hekma/commit/267b4c0))
- `hekma budget set --dry-run` shows what a Run with no agent would breach ([9f86c6e](https://github.com/Ktesio/hekma/commit/9f86c6e))
- closing any parent Run ends the Runs beneath it (#532) ([cc2c774](https://github.com/Ktesio/hekma/commit/cc2c774))
- review fixes for children ending with their parent ([cb050ab](https://github.com/Ktesio/hekma/commit/cb050ab))
- the sweep spares a Run with a busy, held or parked Run beneath it ([0ad0a39](https://github.com/Ktesio/hekma/commit/0ad0a39))
- ending any Run ends every Run beneath it and revokes their credentials ([e0d258d](https://github.com/Ktesio/hekma/commit/e0d258d))
- pausing an agent parks its Runs' calls at the metering proxy (#524) ([86b9cdd](https://github.com/Ktesio/hekma/commit/86b9cdd))
- say what a budget pause parks when only a Run Key reaches the proxy ([5b0ad30](https://github.com/Ktesio/hekma/commit/5b0ad30))
- final review fixes for a budget pause that parks calls ([0736874](https://github.com/Ktesio/hekma/commit/0736874))
- ask before a limit change that breaches at once (#523) ([1533d5d](https://github.com/Ktesio/hekma/commit/1533d5d))
- an Operator's resume overrides a budget pause that paused the agent ([b97ef4a](https://github.com/Ktesio/hekma/commit/b97ef4a))
- review fixes for parking a paused agent's calls ([4a2f404](https://github.com/Ktesio/hekma/commit/4a2f404))
- an agent's pause holds every Run it started, even through an ended Run (#522) ([53f0284](https://github.com/Ktesio/hekma/commit/53f0284))
- pausing an agent parks its Runs' calls at the metering proxy ([1d7bf7e](https://github.com/Ktesio/hekma/commit/1d7bf7e))
- prove the Policy delete plan, and say a declined act was declined ([b57a152](https://github.com/Ktesio/hekma/commit/b57a152))
- plan breaches on Runs with no agent and prove the plan matches the write ([d7a7416](https://github.com/Ktesio/hekma/commit/d7a7416))
- review fixes for the agent-pause fix ([e28445d](https://github.com/Ktesio/hekma/commit/e28445d))
- ask when the breach check cannot run, plan the host's set, and cover policy delete ([ccd8bab](https://github.com/Ktesio/hekma/commit/ccd8bab))
- budget changes act at once on a Run with no agent (#520) ([4dc3624](https://github.com/Ktesio/hekma/commit/4dc3624))
- ask before a limit change that breaches at once ([03bece4](https://github.com/Ktesio/hekma/commit/03bece4))
- an agent's pause holds every Run it started, even through an ended Run ([2f24bc5](https://github.com/Ktesio/hekma/commit/2f24bc5))
- budget changes act at once on a Run with no agent ([8618e55](https://github.com/Ktesio/hekma/commit/8618e55))
- the sweep never takes a paused or held Run (#513) ([6b29bdd](https://github.com/Ktesio/hekma/commit/6b29bdd))
- a compacted Run keeps whether it was priced (#512) ([9177a2f](https://github.com/Ktesio/hekma/commit/9177a2f))
- an in-place upgrade keeps the agents the old host adopted (#514) ([8dfe813](https://github.com/Ktesio/hekma/commit/8dfe813))
- the schema-20 upgrade seeds last activity with the upgrade time (#516) ([9fd020e](https://github.com/Ktesio/hekma/commit/9fd020e))
- stopping the retention task stops a pass in progress (#517) ([d187f26](https://github.com/Ktesio/hekma/commit/d187f26))
- a retention pass cut short still counts the Runs it compacted ([38751ba](https://github.com/Ktesio/hekma/commit/38751ba))
- stopping the retention task stops a pass in progress ([fae4816](https://github.com/Ktesio/hekma/commit/fae4816))
- spare a parked Run that can reach the proxy, whatever its depth ([3f62bc4](https://github.com/Ktesio/hekma/commit/3f62bc4))
- the schema-20 upgrade seeds last activity with the upgrade time ([2ee152c](https://github.com/Ktesio/hekma/commit/2ee152c))
- a held Run that ends frees the Runs it held beneath it ([9e9d13d](https://github.com/Ktesio/hekma/commit/9e9d13d))
- an in-place upgrade keeps the agents the old host adopted ([5a278dd](https://github.com/Ktesio/hekma/commit/5a278dd))
- compaction never stops on an unreadable Policy resolution ([05741c3](https://github.com/Ktesio/hekma/commit/05741c3))
- the sweep never takes a paused or held Run ([a385aa2](https://github.com/Ktesio/hekma/commit/a385aa2))
- a compacted Run keeps whether it was priced ([44e88df](https://github.com/Ktesio/hekma/commit/44e88df))
- hekma-host parity for Handoff and the Shim; honest recovery, upgrade and loss-bound docs; hold mark cleared on release (#506) ([284afd8](https://github.com/Ktesio/hekma/commit/284afd8))
- the pass runs wherever the engine runs; a compacted Run answers 410 over the API; docs agree (#505) ([807b076](https://github.com/Ktesio/hekma/commit/807b076))
- the sweep reads wire Runs by default with operator-set windows, a going-silent Anomaly, mode-only limits, custody 409 (#499) ([0c527f7](https://github.com/Ktesio/hekma/commit/0c527f7))
- the engine-lost note names control.json for a Service Host only ([ae3303f](https://github.com/Ktesio/hekma/commit/ae3303f))
- reconnecting to a detached agent records its own recovery event ([5baf376](https://github.com/Ktesio/hekma/commit/5baf376))
- say when a panic leaves the engine unusable, and stop the reaper ([8cc999f](https://github.com/Ktesio/hekma/commit/8cc999f))
- report crash-detection panics on the diagnostic sink ([cdcf141](https://github.com/Ktesio/hekma/commit/cdcf141))
- the calls store's roll note goes to the diagnostic sink, not stderr ([04ba70c](https://github.com/Ktesio/hekma/commit/04ba70c))
- cumulative temporality and start times, histogram intake, one form per token type (#498) ([67190a1](https://github.com/Ktesio/hekma/commit/67190a1))
- automatic reference covers source and note; compacted Runs refuse new submissions clearly; docs agree (#504) ([a900262](https://github.com/Ktesio/hekma/commit/a900262))
- hekma-host takes the Handoff flags and Shim switch; detached reconnections counted apart; hold mark kept across the roll and cleared on release ([d304609](https://github.com/Ktesio/hekma/commit/d304609))
- a compacted Run is 410 run-compacted, a store error is not a 404 ([ab371f3](https://github.com/Ktesio/hekma/commit/ab371f3))
- the retention task stops at shutdown and reports every failure ([d6409b7](https://github.com/Ktesio/hekma/commit/d6409b7))
- a stored reference replays on a compacted Run; docs and message follow-ups ([7c55c26](https://github.com/Ktesio/hekma/commit/7c55c26))
- box the live Run document in the show answer (clippy large_enum_variant) ([25a5be2](https://github.com/Ktesio/hekma/commit/25a5be2))
- a compacted Run answers over the Control API, retention refusals carry a code ([6a0b817](https://github.com/Ktesio/hekma/commit/6a0b817))
- retention runs wherever the engine runs, legacy-only exemption, window-aware cutoff ([54d49e6](https://github.com/Ktesio/hekma/commit/54d49e6))
- automatic reference covers source and note, compacted Runs refused clearly, docs agree with the code ([b352205](https://github.com/Ktesio/hekma/commit/b352205))
- the metering proxy beyond loopback advertises what it binds, and names its credentials (#496) ([2cc5d02](https://github.com/Ktesio/hekma/commit/2cc5d02))
- the held-child refusal names the ancestor that really holds it ([c592fc9](https://github.com/Ktesio/hekma/commit/c592fc9))
- calls table, RFC 3339 offsets, honest messages and help, proxy set output (#497) ([d33f8e2](https://github.com/Ktesio/hekma/commit/d33f8e2))
- review round on the sweep and the held-child refusal ([818aeb7](https://github.com/Ktesio/hekma/commit/818aeb7))
- resume on a wire child held by its paused parent is refused, not reported as released ([941b7fc](https://github.com/Ktesio/hekma/commit/941b7fc))
- a start that key custody refuses answers 409 custody-refused, not 500 ([f432188](https://github.com/Ktesio/hekma/commit/f432188))
- a Scent-Check Mode alone is a limits change ([75404fc](https://github.com/Ktesio/hekma/commit/75404fc))
- a series the window evicts and recreates opens a new cumulative window ([def5bbc](https://github.com/Ktesio/hekma/commit/def5bbc))
- the unscented Anomaly has one spelling in events and storage ([ebf70f8](https://github.com/Ktesio/hekma/commit/ebf70f8))
- the receiver reads one form per token type, and an absent histogram count is zero ([186be8f](https://github.com/Ktesio/hekma/commit/186be8f))
- own variant for an unanswered start check, per-variant notes, OS-cfg-free held-port test ([98f82ad](https://github.com/Ktesio/hekma/commit/98f82ad))
- serve --help describes --otlp-endpoint as it is today; telemetry.md stops placing the export in 0.11.0 ([beec473](https://github.com/Ktesio/hekma/commit/beec473))
- hekma.run.anomalies no longer counts the flags a Run already had after a restart ([db5922d](https://github.com/Ktesio/hekma/commit/db5922d))
- the inbound receiver's refusals and credential note match the code ([5c82e05](https://github.com/Ktesio/hekma/commit/5c82e05))
- the exporter writes aggregationTemporality 2 (cumulative) on sums and histograms ([2936deb](https://github.com/Ktesio/hekma/commit/2936deb))
- proxy loopback probe, wildcard binds, and --proxy-public-host validation (round 2) ([d3935ed](https://github.com/Ktesio/hekma/commit/d3935ed))
- set --json falls back to the recorded port like show; docs lines that said wire hold had not shipped ([14fcbe8](https://github.com/Ktesio/hekma/commit/14fcbe8))
- an unencoded +HH:MM zone is accepted, from/to echo as UTC, nothing past year 9999 ([ade2caa](https://github.com/Ktesio/hekma/commit/ade2caa))
- the metering proxy beyond loopback says what it binds and what a credential is ([90d06b3](https://github.com/Ktesio/hekma/commit/90d06b3))
- `hekma proxy set` tells the truth under a serve flag and prints the show shape ([c9a93ef](https://github.com/Ktesio/hekma/commit/c9a93ef))
- `hekma run show` prints an honest dash for the dollars of an unpriced Run ([d7de71e](https://github.com/Ktesio/hekma/commit/d7de71e))
- messages that were false or named a value nobody typed ([d25ead1](https://github.com/Ktesio/hekma/commit/d25ead1))
- the calls table keeps ids and start times whole, and ps shows a held cell whole ([06da492](https://github.com/Ktesio/hekma/commit/06da492))
- from/to take any RFC 3339 offset, token_id is validated, the record JSON is pinned ([4cc84c9](https://github.com/Ktesio/hekma/commit/4cc84c9))
- #484's tests take the engine locks through their named scopes (main doesn't compile) (#494) ([86052c6](https://github.com/Ktesio/hekma/commit/86052c6))
- take the engine locks through their named scopes in #484's tests ([1a1864d](https://github.com/Ktesio/hekma/commit/1a1864d))
- stop the snapshot reload scanning run_identities per Run, and skip it for own commits ([edc5bff](https://github.com/Ktesio/hekma/commit/edc5bff))
- spell the fast path's depth list out instead of a global cell ([7935ff5](https://github.com/Ktesio/hekma/commit/7935ff5))
- the fast activity path takes only rows it can read ([5d7062e](https://github.com/Ktesio/hekma/commit/5d7062e))
- the 24-2 and 24-3 supervisor tests read the event bus through shared ([b7b52b8](https://github.com/Ktesio/hekma/commit/b7b52b8))
- run the CLI on a 16 MiB thread so Windows' 1 MiB main stack cannot overflow in clap ([023f3ca](https://github.com/Ktesio/hekma/commit/023f3ca))
- TCK stub reads on a blocking socket; custody tests stop printing secret-shaped text ([a8a6203](https://github.com/Ktesio/hekma/commit/a8a6203))
- the main-side OTLP client tests build through with_ca ([365bd6c](https://github.com/Ktesio/hekma/commit/365bd6c))
- parse the credential body through the shared optional-body reader ([01c8007](https://github.com/Ktesio/hekma/commit/01c8007))
- agent logs --follow's final drain retries on empty polls again (#404) ([d98f6e7](https://github.com/Ktesio/hekma/commit/d98f6e7))
- settle the logs-follow final drain on quiet-after-content ([7e6c9f7](https://github.com/Ktesio/hekma/commit/7e6c9f7))
- size the limit clear list by its field count, not the request ([1885c35](https://github.com/Ktesio/hekma/commit/1885c35))
- 24-3's supervisor tests reach the moved running map and backend ([b3e5ae9](https://github.com/Ktesio/hekma/commit/b3e5ae9))
- getrandom 0.4 fill in the handoff token ([ea414eb](https://github.com/Ktesio/hekma/commit/ea414eb))
- the run-view test fixture sets 22-4's bypass field ([0f170d8](https://github.com/Ktesio/hekma/commit/0f170d8))
- getrandom 0.4 fill in the shim secret and the proc spawn token ([fa7e960](https://github.com/Ktesio/hekma/commit/fa7e960))
- the run-view test fixture sets 19-5's reconciled field ([632b3d3](https://github.com/Ktesio/hekma/commit/632b3d3))
- the OTLP client coverage tests build through with_ca ([1ca86b6](https://github.com/Ktesio/hekma/commit/1ca86b6))
- the Discovery test fixture sets 22-5's public proxy URL ([4f89291](https://github.com/Ktesio/hekma/commit/4f89291))
- the run-view test fixture sets 23-4's disposition and hold fields ([1724265](https://github.com/Ktesio/hekma/commit/1724265))
- the run-view test fixture sets 23-2's activity and lease fields ([d4e20dc](https://github.com/Ktesio/hekma/commit/d4e20dc))
- the run-view test fixture sets 22-2's custody field ([af325dc](https://github.com/Ktesio/hekma/commit/af325dc))
- port 21-5's and 22-1's additions to 23-1's shared-proxy APIs ([b4923bf](https://github.com/Ktesio/hekma/commit/b4923bf))
- getrandom 0.4 fill in the credential mint; spell 22-1's new fields in 21-5's cli tests ([760a9a8](https://github.com/Ktesio/hekma/commit/760a9a8))
- keep the host-level refusal classes in the shared fan-out summary ([577bbf3](https://github.com/Ktesio/hekma/commit/577bbf3))
- carry 21-5's refusal tests and 21-6's RunLimits fields through the merge ([fcd08dd](https://github.com/Ktesio/hekma/commit/fcd08dd))
- a released own child killed by a signal is no longer called adopted (#390) ([0787958](https://github.com/Ktesio/hekma/commit/0787958))
- refuse non-object start/stop/drain bodies; pin the run parent-id arms (#392) ([c71319a](https://github.com/Ktesio/hekma/commit/c71319a))
- call getrandom::fill, the 0.4 name for getrandom() ([fa6887a](https://github.com/Ktesio/hekma/commit/fa6887a))
- promise hold-queue order on release, not upstream order ([b9db57a](https://github.com/Ktesio/hekma/commit/b9db57a))
- a busy foreign-commit reload is retried next tick, not reported ([39b8547](https://github.com/Ktesio/hekma/commit/39b8547))
- record a recovery event only when a start reconciled something ([ea61869](https://github.com/Ktesio/hekma/commit/ea61869))
- a call parked at a hold when the host is killed closes as held; call records use the documented values (phase 6) ([f09cd17](https://github.com/Ktesio/hekma/commit/f09cd17))
- a Shim that dies no longer makes its live agent look crashed (phase 2) ([74d32a3](https://github.com/Ktesio/hekma/commit/74d32a3))
- keep the lock-timing site key off the process-global audit line ([5d3d34c](https://github.com/Ktesio/hekma/commit/5d3d34c))
- a graceful stop answers parked calls at once; R1.7 tested end to end ([cf1a92a](https://github.com/Ktesio/hekma/commit/cf1a92a))
- calls pages merge segments by id, refusals stand with no store, the model mask catches embedded tokens (19-4 review 1) ([d037feb](https://github.com/Ktesio/hekma/commit/d037feb))
- the scan budget is a parameter, not a thread-local seam; the empty calls listing is a 200 in the route table (19-4) ([bf10225](https://github.com/Ktesio/hekma/commit/bf10225))
- review round 1 — budget taken as bytes arrive, billed responses always recorded (23-1) ([ca2403a](https://github.com/Ktesio/hekma/commit/ca2403a))
- a Run without an Agent Instance shows its usage in run show and GET /v0/runs/{id} (23-1) ([92bfb2f](https://github.com/Ktesio/hekma/commit/92bfb2f))
- null clears a custodied key, show carries binding-not-found; the detach refusal names the proxy; identification table tests (23-1) ([7cc92c0](https://github.com/Ktesio/hekma/commit/7cc92c0))
- show the legacy-route note on the adopted agent's own row (23-1) ([0acfa7e](https://github.com/Ktesio/hekma/commit/0acfa7e))
- keep a binding refusal typed across the writer, with error codes and exit classes; binding CLI tests (23-1) ([00667f4](https://github.com/Ktesio/hekma/commit/00667f4))
- a used refresh credential in a URL is reuse, the URL-scan overflow is reported, and a Caller's store 500 is fixed (22-1 review 3) ([f191adb](https://github.com/Ktesio/hekma/commit/f191adb))
- keys re-read on every open path, reuse scoped to its launch, used refresh credentials leave with their keys (22-1 review 2 lows) ([f1ff13e](https://github.com/Ktesio/hekma/commit/f1ff13e))
- the proxy-access class is refused on every route family (23-1) ([14e3e43](https://github.com/Ktesio/hekma/commit/14e3e43))
- engine notes for the Operator only, and a bounded pre-auth URL scan (22-1 review 2) ([8bcc595](https://github.com/Ktesio/hekma/commit/8bcc595))
- credentials resolve before any lock or write; revocation never fails open; per-Run external ids (22-1) ([5646a03](https://github.com/Ktesio/hekma/commit/5646a03))
- budget dollar flags take a plain amount, like policy (21-6) ([2af7b70](https://github.com/Ktesio/hekma/commit/2af7b70))
- a Caller's open-time ceilings land in its own layer; a token-shaped operator secret still resolves (22-1) ([9eaebd2](https://github.com/Ktesio/hekma/commit/9eaebd2))
- the review's low findings on the verbs and the set routes (21-6) ([d2c3cc4](https://github.com/Ktesio/hekma/commit/d2c3cc4))
- the unpriced re-arm case carries a real latch; the trigger is context, not a path pin (21-6) ([781d567](https://github.com/Ktesio/hekma/commit/781d567))
- a Caller's limits apply only while tighter; rows keep their source; limits-changed carries its own time (21-6) ([9110ffc](https://github.com/Ktesio/hekma/commit/9110ffc))
- ceilings above i64 are refused; the crash-gap adoption leg arms its budget with no engine evaluating; a same-millisecond run-id flake (21-6) ([83a9e7e](https://github.com/Ktesio/hekma/commit/83a9e7e))
- a transition after its owner Run ended still matches a Selector (21-5) ([d98a961](https://github.com/Ktesio/hekma/commit/d98a961))
- the SSE Selector filter reads open Runs from the snapshot, lock-free (21-5) ([ec00b6f](https://github.com/Ktesio/hekma/commit/ec00b6f))
- ps renders CONTROL whole, hints the full continuation, keeps the footer on an empty page; GET /v0/runs defaults to 50 (21-5) ([feec460](https://github.com/Ktesio/hekma/commit/feec460))
- the ps gate runs in CI, retries over the whole set; the exit-fold test runs again (21-5) ([12eb42c](https://github.com/Ktesio/hekma/commit/12eb42c))
- SSE resume subscribes before the replay, reads it lazily, dedups only the replayed range (21-5) ([45c0419](https://github.com/Ktesio/hekma/commit/45c0419))
- Selector listings page every match; an exact final page ends the read (21-5) ([699c6b9](https://github.com/Ktesio/hekma/commit/699c6b9))
- the SSE replay queue is stream state, not one-shot (21-5) ([c5ee211](https://github.com/Ktesio/hekma/commit/c5ee211))
- Blocking::event_subject_labels joins the facade parity set (21-5) ([bac6c43](https://github.com/Ktesio/hekma/commit/bac6c43))
- the clippy -D warnings sweep (21-5) ([a377d3f](https://github.com/Ktesio/hekma/commit/a377d3f))
- policy dollars render through the currency module; the breach leg stops once (21-3) ([71a352d](https://github.com/Ktesio/hekma/commit/71a352d))
- a Policy change merges over the fresh row; open reads the fingerprint first (21-3) ([94f5087](https://github.com/Ktesio/hekma/commit/94f5087))
- a reload means the policy table moved since the last load (21-3) ([114ba76](https://github.com/Ktesio/hekma/commit/114ba76))
- the corrupt-default restore carries through the in-job re-read (21-3) ([05446d7](https://github.com/Ktesio/hekma/commit/05446d7))
- the round-3 clippy sweep (21-3) ([46e32be](https://github.com/Ktesio/hekma/commit/46e32be))
- content-fingerprinted policy changes, atomic creates, small surface refusals (21-3) ([1d7eb3d](https://github.com/Ktesio/hekma/commit/1d7eb3d))
- the round-3 lows — fail-closed tightens, spent breaches stay spent, honest inputs (21-3) ([16bdd3b](https://github.com/Ktesio/hekma/commit/16bdd3b))
- a failed policy reload retries every tick; a degraded cache still plans writes (21-3) ([4f3783e](https://github.com/Ktesio/hekma/commit/4f3783e))
- a raise re-arms from any engine; the supervising engine re-checks on reload (21-3) ([0befce7](https://github.com/Ktesio/hekma/commit/0befce7))
- fresh inputs for every matched instance's re-resolve (21-3) ([f935e17](https://github.com/Ktesio/hekma/commit/f935e17))
- the review round's smaller money and surface fixes (21-3) ([682f624](https://github.com/Ktesio/hekma/commit/682f624))
- the upgrade finish claims its rows, so concurrent opens emit one event (21-3) ([d284a93](https://github.com/Ktesio/hekma/commit/d284a93))
- a Rate needs both directions, non-zero, on every surface (21-3) ([b822467](https://github.com/Ktesio/hekma/commit/b822467))
- a child Run's usage prices at its own resolved Rate (21-3) ([6dbc5f9](https://github.com/Ktesio/hekma/commit/6dbc5f9))
- a fresh Run's start fence resolves the Policies its bound labels select (21-3) ([e0f5587](https://github.com/Ktesio/hekma/commit/e0f5587))
- a foreign engine's change leaves the breach to the supervisor; child latches re-arm on unenforced ceilings (21-3) ([35a0ba2](https://github.com/Ktesio/hekma/commit/35a0ba2))
- a degraded policy cache fails closed without disarming (21-3) ([f2fd7d7](https://github.com/Ktesio/hekma/commit/f2fd7d7))
- agent logs --follow's final drain retries on empty polls again ([1aad776](https://github.com/Ktesio/hekma/commit/1aad776))
- the adversarial review round on Policies (21-3) ([b5f3353](https://github.com/Ktesio/hekma/commit/b5f3353))
- keep duplicate control-body keys a 400 and document the object-only rule ([8e5af42](https://github.com/Ktesio/hekma/commit/8e5af42))
- refuse non-object control bodies and pin the direct-only open-children count ([59b9f04](https://github.com/Ktesio/hekma/commit/59b9f04))
- the FR-60 per-limit rule, the tie direction, and the warn-default test sweep (21-3) ([84bcf75](https://github.com/Ktesio/hekma/commit/84bcf75))
- dedupe label removals with a set, not a request-sized Vec (CodeQL) ([cc926a9](https://github.com/Ktesio/hekma/commit/cc926a9))
- no panic when no Policy sets a limit (21-3) ([7aa1517](https://github.com/Ktesio/hekma/commit/7aa1517))
- a Policy change matches bound labels only, reaches every match, and fails closed on unreadable inputs (21-3) ([5aa220a](https://github.com/Ktesio/hekma/commit/5aa220a))
- a released own child killed by a signal is no longer called adopted (#387) ([aba1711](https://github.com/Ktesio/hekma/commit/aba1711))
- write control.json before the Control API answers anything ([2408f80](https://github.com/Ktesio/hekma/commit/2408f80))
- reads show a dead recorded process as failed, writing nothing ([cd67862](https://github.com/Ktesio/hekma/commit/cd67862))
- retry the control.json rename; tests treat a dead host's file as no host ([3226a43](https://github.com/Ktesio/hekma/commit/3226a43))
- the auto-started host no longer inherits the CLI's stdio on Windows ([8a45fab](https://github.com/Ktesio/hekma/commit/8a45fab))
- a connect that times out was never sent (Windows closed-port shape) ([67417ae](https://github.com/Ktesio/hekma/commit/67417ae))
- keep the label-key doc free of a dollar sign (currency gate) ([41b98c0](https://github.com/Ktesio/hekma/commit/41b98c0))
- adapt perf-budgets to sysinfo 0.40 Result-returning constructors ([09a3368](https://github.com/Ktesio/hekma/commit/09a3368))
- never clip a table header; let value columns grow with the terminal (#367) ([189044f](https://github.com/Ktesio/hekma/commit/189044f))
- effective owner exemption under the org + allowlist the agent account (#359) ([c46b04d](https://github.com/Ktesio/hekma/commit/c46b04d))
- never clip a table header; let value columns grow with the terminal ([82234fb](https://github.com/Ktesio/hekma/commit/82234fb))
- make the owner exemption effective under the org and allowlist the agent account ([81ce9bd](https://github.com/Ktesio/hekma/commit/81ce9bd))
- normalize RUNNER_TEMP to a POSIX path so tar never reads a drive-letter host ([6ab96b1](https://github.com/Ktesio/hekma/commit/6ab96b1))
- strip sha256sum's Windows binary-mode marker from the digest compare ([028c0b4](https://github.com/Ktesio/hekma/commit/028c0b4))
- cross-OS CI fallout — drain overrun fixture, readiness budget wording, CodeQL assert labels ([b5eb1f3](https://github.com/Ktesio/hekma/commit/b5eb1f3))
- reject a non-regular outbox journal instead of reading it as clean (#344) ([3dcf845](https://github.com/Ktesio/hekma/commit/3dcf845))
- name the journal path in the repair open error — Windows fails the open before the regular-file guard ([68268c1](https://github.com/Ktesio/hekma/commit/68268c1))
- repair_torn_tail rejects a non-regular journal instead of reading it as clean ([f1b939e](https://github.com/Ktesio/hekma/commit/f1b939e))
- scale the TCK section-wait budget up on Windows ([1dee82e](https://github.com/Ktesio/hekma/commit/1dee82e))
- scale the TCK section-wait budget up on Windows ([3f81a83](https://github.com/Ktesio/hekma/commit/3f81a83))
- the detached-wedge P4 pin must not race the on-failure rebind ([8a7ca44](https://github.com/Ktesio/hekma/commit/8a7ca44))
- the adopted-handle exit-code probe conflates WAIT_TIMEOUT with WAIT_FAILED ([075c5f2](https://github.com/Ktesio/hekma/commit/075c5f2))
- name the detached-wedge teardown's silent skip paths ([c783414](https://github.com/Ktesio/hekma/commit/c783414))
- anchored self-exit for the drain drills' lingering subjects ([fca20a8](https://github.com/Ktesio/hekma/commit/fca20a8))
- anchored, resumable self-exit for the reference gateway ([43e3934](https://github.com/Ktesio/hekma/commit/43e3934))
- match drain-cause command needles in their wire form ([979208c](https://github.com/Ktesio/hekma/commit/979208c))
- data-driven Windows gate for the coop-paused orphan crash drill ([760d255](https://github.com/Ktesio/hekma/commit/760d255))
- anchored self-exit for the TCK drain fixtures on Windows ([0eb0020](https://github.com/Ktesio/hekma/commit/0eb0020))
- anchored self-exit fixture for the drain-route drill on Windows ([74f73fa](https://github.com/Ktesio/hekma/commit/74f73fa))
- reach the drain-verb DrainOutcome by domain path ([9261272](https://github.com/Ktesio/hekma/commit/9261272))
- post-merge repairs — boundary OS-cfg, Windows idle_file root, ai44 pin ([c2daa80](https://github.com/Ktesio/hekma/commit/c2daa80))
- 18-5 review round 1 — run-level proof wiring, honest brackets, leak-free legs ([43f4932](https://github.com/Ktesio/hekma/commit/43f4932))
- 18-4 review round 1 — resume-kind gating, honest overrun edges, mutation-proof pins ([b38cd1e](https://github.com/Ktesio/hekma/commit/b38cd1e))
- 18-3 review round 1 — reset-write atomicity, streak forgiveness, mutation-proof pins ([4fbc511](https://github.com/Ktesio/hekma/commit/4fbc511))
- 18-2 review round 1 — pause-window reset, expiry honesty, mutation-proof deadline pins ([6eadf80](https://github.com/Ktesio/hekma/commit/6eadf80))
- 18-1 review round 1 — http probe honesty, loopback enforcement, deadline wall, verification gaps ([c492a2c](https://github.com/Ktesio/hekma/commit/c492a2c))
- 19-1 review round 1 — 15 findings (gate overshoot, audit strength, artifact discrimination, CLI honesty) ([8538846](https://github.com/Ktesio/hekma/commit/8538846))
- serialize config set's read-modify-write across processes (#331) ([c8e27ca](https://github.com/Ktesio/hekma/commit/c8e27ca))
- drop retired names and planning ids from user-facing text; probe the site's sitemap; rewrite the README ([9b889ec](https://github.com/Ktesio/hekma/commit/9b889ec))
- serialize config set's read-modify-write across processes ([84a7e3a](https://github.com/Ktesio/hekma/commit/84a7e3a))
- stop paused agents gracefully — resume before the stop ladder (#327) ([0f55b9c](https://github.com/Ktesio/hekma/commit/0f55b9c))
- never stop a live owner's attached agent from a benign command (#326) ([b83b333](https://github.com/Ktesio/hekma/commit/b83b333))
- probe owner liveness by the signaled handle, not identity alone ([9ab43c4](https://github.com/Ktesio/hekma/commit/9ab43c4))
- stop paused agents gracefully — resume before the stop ladder ([6b65494](https://github.com/Ktesio/hekma/commit/6b65494))
- never stop a live owner's attached agent from a benign command ([72defc7](https://github.com/Ktesio/hekma/commit/72defc7))
- bump rustls-webpki 0.103.16 + webpki-roots 1.0.10 (RUSTSEC-2026-0381/-0382) (#318) ([bb9f1cd](https://github.com/Ktesio/hekma/commit/bb9f1cd))
- retry transient loopback refusals in the probe's observed calls (#317) ([0032706](https://github.com/Ktesio/hekma/commit/0032706))
- finish the options debug-render pin — the 17-4 log_capture field joins the initializer (17-4) ([f019c95](https://github.com/Ktesio/hekma/commit/f019c95))
- windows-latest compile leg — the binary_flags 0600 write joins the control_api cfg convention (17-4) ([290f672](https://github.com/Ktesio/hekma/commit/290f672))
- CI round — stable-clippy as_chunks, data-driven OS skips, the Windows env floor, and the outbox-failure pin (17-4) ([57e80e4](https://github.com/Ktesio/hekma/commit/57e80e4))
- match the Windows env floor case-insensitively ([b76d50e](https://github.com/Ktesio/hekma/commit/b76d50e))
- hekma-engine 0.8.0 — the version slot v0.11.0 shipped, and the host-mode surface extends next ([fe99085](https://github.com/Ktesio/hekma/commit/fe99085))
- refuse the asterisk-form target in the observed relay (+ fault-arm coverage pins) (#309) ([334cf74](https://github.com/Ktesio/hekma/commit/334cf74))
- compensate the committed state when a transition's event append fails (spec 16-3) (#302) ([e3631ee](https://github.com/Ktesio/hekma/commit/e3631ee))

### Documentation

- v0.12.0 step-5 docs flip — published crates, shipped banners, steps 1–4 recorded (#563) ([3543446](https://github.com/Ktesio/hekma/commit/3543446))
- v0.12.0 step-5 docs flip — published crates, shipped banners, steps 1-4 recorded ([b7f0082](https://github.com/Ktesio/hekma/commit/b7f0082))
- Gemini CLI's Login with Google, tried under the acp kind (#562) ([a6b056e](https://github.com/Ktesio/hekma/commit/a6b056e))
- Gemini CLI's Login with Google, tried under the acp kind ([0e025cd](https://github.com/Ktesio/hekma/commit/0e025cd))
- README and the control-plane pages say 0.12.0 is released ([03fbc25](https://github.com/Ktesio/hekma/commit/03fbc25))
- run-verify GitHub Copilot CLI and Claude Code under the acp kind; check Gemini CLI (#559) ([de6bb4e](https://github.com/Ktesio/hekma/commit/de6bb4e))
- drop the planning reference from the release-go entry (check_docs) ([76105ba](https://github.com/Ktesio/hekma/commit/76105ba))
- v0.12.0 release surface — honest version arrows, shipped banners, pins, the release go ([0f6947b](https://github.com/Ktesio/hekma/commit/0f6947b))
- run-verify GitHub Copilot CLI and Claude Code under the acp kind; check Gemini CLI ([591974e](https://github.com/Ktesio/hekma/commit/591974e))
- the lifecycle refusal names run close for all four verbs, reaches a keyless Run with a keyed Run beneath, and the verbs act on a Run with a wire path (#558) ([f937e46](https://github.com/Ktesio/hekma/commit/f937e46))
- the lifecycle refusal names run close for all four verbs, reaches a keyless Run with a keyed Run beneath, and the verbs act on a Run with a wire path ([e45093c](https://github.com/Ktesio/hekma/commit/e45093c))
- a held Run nothing above holds is not said to hold a hold of its own ([0aacd2e](https://github.com/Ktesio/hekma/commit/0aacd2e))
- an observed Run is not listed among Runs with no Lease, and the Selectors entry says child calls are held at the proxy (#550) ([fa3fe4d](https://github.com/Ktesio/hekma/commit/fa3fe4d))
- the review's fixes - the observed-Lease rule as code has it, the exit-4 bullet and runs page, and a release-notes line ([297a878](https://github.com/Ktesio/hekma/commit/297a878))
- an observed Run is not listed among Runs with no Lease, and the Selectors entry says child calls are held at the proxy ([2be149d](https://github.com/Ktesio/hekma/commit/2be149d))
- a raised ceiling does not resume a paused agent; observed Runs, refusals and a failed stop (#544) ([c1a3ba5](https://github.com/Ktesio/hekma/commit/c1a3ba5))
- the set result's outcome list names the hold family's ([1b8d786](https://github.com/Ktesio/hekma/commit/1b8d786))
- review fixes for the observed-Run and failed-stop wording ([1df1b69](https://github.com/Ktesio/hekma/commit/1df1b69))
- a raised ceiling does not resume a paused agent; observed Runs, refusals and a failed stop ([1acd25f](https://github.com/Ktesio/hekma/commit/1acd25f))
- the open-Run caps count every open Run, and when a kept Run returns to active (#539) ([c59ee2c](https://github.com/Ktesio/hekma/commit/c59ee2c))
- review nits for the idle silent cause ([0a18dc7](https://github.com/Ktesio/hekma/commit/0a18dc7))
- review fixes for the cap wording and the per-parent message ([81c8023](https://github.com/Ktesio/hekma/commit/81c8023))
- the open-Run caps count every open Run, and when a kept Run returns to active ([22740ab](https://github.com/Ktesio/hekma/commit/22740ab))
- an agent's budget pause lifts on a resume or a ceiling change; a failed normal stop leaves the agent (#534) ([fe2de93](https://github.com/Ktesio/hekma/commit/fe2de93))
- label the DispositionOutcome change as breaking; say any call still parked ([34b0b12](https://github.com/Ktesio/hekma/commit/34b0b12))
- match the refusal's three wordings and drop a stale comment ([c833dea](https://github.com/Ktesio/hekma/commit/c833dea))
- review fixes for the pause-lift and failed-stop wording ([e9c1cf0](https://github.com/Ktesio/hekma/commit/e9c1cf0))
- an agent's budget pause lifts on a resume or a ceiling change; a failed normal stop leaves the agent ([7c32511](https://github.com/Ktesio/hekma/commit/7c32511))
- ending a Run ends every Run beneath it; the sweep keeps a Run with work beneath ([84956c2](https://github.com/Ktesio/hekma/commit/84956c2))
- correct the item-27 doc slips, and show a cut-short pass's count in `hekma run retention` (#521) ([6d81ffc](https://github.com/Ktesio/hekma/commit/6d81ffc))
- tighten the item-27 corrections after review ([a379c5d](https://github.com/Ktesio/hekma/commit/a379c5d))
- correct the item-27 doc slips, and show a cut-short pass's count in `hekma run retention` ([099b6fc](https://github.com/Ktesio/hekma/commit/099b6fc))
- say what a detached agent survives, and correct the docs-port doc slips (#515) ([f349546](https://github.com/Ktesio/hekma/commit/f349546))
- the schema-20 seed fix never shipped, and a migrated store keeps its seed ([ee8d0e8](https://github.com/Ktesio/hekma/commit/ee8d0e8))
- an in-place upgrade also stops a detached agent outside a Shim ([d512432](https://github.com/Ktesio/hekma/commit/d512432))
- say what a detached agent survives, and correct the item-25 doc slips ([119f7f7](https://github.com/Ktesio/hekma/commit/119f7f7))
- write int-db7d6e's acceptance check as a bare runnable line ([746075c](https://github.com/Ktesio/hekma/commit/746075c))
- write int-hzymw7's acceptance checks as bare runnable lines ([2d547e6](https://github.com/Ktesio/hekma/commit/2d547e6))
- Shim survival, upgrade and update effects, crash recovery, usage loss bound; records ([7266daf](https://github.com/Ktesio/hekma/commit/7266daf))
- 410 run-compacted, about-daily wording, error-code families, embedding note ([ae1c731](https://github.com/Ktesio/hekma/commit/ae1c731))
- retention and compaction docs say what the code does ([9210a4d](https://github.com/Ktesio/hekma/commit/9210a4d))
- the 401 row names every revoked class; v1 start times; the process-start comment ([3749652](https://github.com/Ktesio/hekma/commit/3749652))
- fold the sweep, custody and scent-check notes into their unreleased entries ([c238259](https://github.com/Ktesio/hekma/commit/c238259))
- custody-refused start (409) and a mode-only limits change ([dd5c366](https://github.com/Ktesio/hekma/commit/dd5c366))
- make the announce, credential, 503, start-time and anomaly statements exact ([34bfbc9](https://github.com/Ktesio/hekma/commit/34bfbc9))
- document the depth, Policy and label fields on usage and breach events ([0e6298e](https://github.com/Ktesio/hekma/commit/0e6298e))
- an announcing call under enforce is served and counted served ([a75a5d0](https://github.com/Ktesio/hekma/commit/a75a5d0))
- changelog and release notes for the review round; decision on the calls table and the from/to echo ([a8ed76d](https://github.com/Ktesio/hekma/commit/a8ed76d))
- changelog, release notes and decisions for the docs-port CLI fixes ([6b679ad](https://github.com/Ktesio/hekma/commit/6b679ad))
- match the docs to what the binary does (custody, calls, announce, holds, gateways) (#495) ([1ac59bc](https://github.com/Ktesio/hekma/commit/1ac59bc))
- point the ps and run retention links at their headings' anchors ([06bb85c](https://github.com/Ktesio/hekma/commit/06bb85c))
- review fixes (hekma-host Host guard, held children, ps identity, anchors, forbidden row) ([408aceb](https://github.com/Ktesio/hekma/commit/408aceb))
- attach.md shows wire hold as shipped; the announce and proxy-access credentials are live ([810d530](https://github.com/Ktesio/hekma/commit/810d530))
- make the docs agree with the binary (key custody, per-call records, announce, holds, identity headers) ([cbc818b](https://github.com/Ktesio/hekma/commit/cbc818b))
- correct the delete dry-run fallback counts in int-ykv4k5 ac2 ([3317db7](https://github.com/Ktesio/hekma/commit/3317db7))
- the records/docs-only fast path in the CI policy ([0e487ca](https://github.com/Ktesio/hekma/commit/0e487ca))
- coverage runs on cargo-llvm-cov with nextest ([e9c2bf0](https://github.com/Ktesio/hekma/commit/e9c2bf0))
- match the docs to what the hekma binary does (#456) ([eff9fb5](https://github.com/Ktesio/hekma/commit/eff9fb5))
- match the docs to what the hekma binary does ([183897c](https://github.com/Ktesio/hekma/commit/183897c))
- crash-drill progress and leaked paused test agents ([9da9347](https://github.com/Ktesio/hekma/commit/9da9347))
- state what a hard crash can lose ([2f58c59](https://github.com/Ktesio/hekma/commit/2f58c59))
- the service-manager table as a list (readable at phone width) ([eb776bb](https://github.com/Ktesio/hekma/commit/eb776bb))
- the Shim in the architecture page, Unreleased banners, the phase split in the spec change log and deferred work ([308650e](https://github.com/Ktesio/hekma/commit/308650e))
- record the gates and coverage in the spec change log ([50811d1](https://github.com/Ktesio/hekma/commit/50811d1))
- otlp-metrics v2, the v1 deprecation and migration, https collectors ([3b50608](https://github.com/Ktesio/hekma/commit/3b50608))
- record the gates and coverage in the spec change log ([0d7c20c](https://github.com/Ktesio/hekma/commit/0d7c20c))
- the metering proxy beyond loopback, in every page that promised it ([6dc0c9d](https://github.com/Ktesio/hekma/commit/6dc0c9d))
- record the gates and coverage in the spec change log ([35eb7ee](https://github.com/Ktesio/hekma/commit/35eb7ee))
- plain headings on the gateways page, linked by their GitHub slugs ([4378bf9](https://github.com/Ktesio/hekma/commit/4378bf9))
- record the gates and coverage in the spec change log ([156d6a9](https://github.com/Ktesio/hekma/commit/156d6a9))
- hold, release, reroute and reject — metering proxy, Runs, commands, Control API, records ([c4c487b](https://github.com/Ktesio/hekma/commit/c4c487b))
- inbound OTLP — telemetry, announce, runs, Control API, hosting, records ([a14e0e6](https://github.com/Ktesio/hekma/commit/a14e0e6))
- slot_dimension keeps its own doc comment ([2bcfa6d](https://github.com/Ktesio/hekma/commit/2bcfa6d))
- the custody keys as a list (reads at phone width) ([89cf838](https://github.com/Ktesio/hekma/commit/89cf838))
- child-Run attribution, the proxy's refuse-only URL rule in the Run Keys notes, the detach rule and the block row ([2286c9b](https://github.com/Ktesio/hekma/commit/2286c9b))
- per-call records — the proxy page, commands, Control API, embedding, architecture, testing, release banners and deferred work (19-4) ([7ad1934](https://github.com/Ktesio/hekma/commit/7ad1934))
- the shared proxy's new deferrals and the earlier entries it closes (23-1) ([33334d5](https://github.com/Ktesio/hekma/commit/33334d5))
- move every page from the per-agent listener to the shared metering proxy; bindings in commands and control-api; wire Runs (23-1) ([df46b63](https://github.com/Ktesio/hekma/commit/df46b63))
- the shared metering proxy's Unreleased banners in CHANGELOG and release notes (23-1) ([e7f82d6](https://github.com/Ktesio/hekma/commit/e7f82d6))
- the metering proxy and proxy-wire v1, and the docs check learns hekma binding (23-1) ([57a0aa0](https://github.com/Ktesio/hekma/commit/57a0aa0))
- 23-4 approved for build; O1–O10 await Islam's rulings ([e89b725](https://github.com/Ktesio/hekma/commit/e89b725))
- 23-4 wire hold, release, reroute and reject (draft for review) ([6ddc08a](https://github.com/Ktesio/hekma/commit/6ddc08a))
- 23-3 approved for build; O1–O8 await Islam's rulings ([f45611b](https://github.com/Ktesio/hekma/commit/f45611b))
- 23-3 inbound OTLP and observed Runs (draft for review) ([28a8d5e](https://github.com/Ktesio/hekma/commit/28a8d5e))
- 23-2 approved for build; O1–O8 await Islam's rulings ([33fbf0d](https://github.com/Ktesio/hekma/commit/33fbf0d))
- 23-2 self-announce, run identities and Leases (draft for review) ([1a2dfc7](https://github.com/Ktesio/hekma/commit/1a2dfc7))
- 22-3 approved for build; O1–O7 await Islam's rulings ([20e618a](https://github.com/Ktesio/hekma/commit/20e618a))
- Run Keys routes in the Control API table, 'What works on main', and the launch-scoped reuse wording (22-1) ([d341c7d](https://github.com/Ktesio/hekma/commit/d341c7d))
- 22-3 Scent-Check Modes (draft for review) ([aae9567](https://github.com/Ktesio/hekma/commit/aae9567))
- 22-2 approved for build; O1–O12 await Islam's rulings ([653bb66](https://github.com/Ktesio/hekma/commit/653bb66))
- 22-2 key custody by default (draft for review) ([b2742b6](https://github.com/Ktesio/hekma/commit/b2742b6))
- run keys after fix round 4; records: the spec change log (22-1) ([cf9ea30](https://github.com/Ktesio/hekma/commit/cf9ea30))
- Run Keys after fix round 3; records: the spec change log and the listener deferral (22-1) ([55bb5ea](https://github.com/Ktesio/hekma/commit/55bb5ea))
- Run Keys after the security fix round; records: deferrals and the spec change log (22-1) ([aed2dcd](https://github.com/Ktesio/hekma/commit/aed2dcd))
- Run Keys move from planned to available; Control API classes, matrix and routes (22-1) ([5477591](https://github.com/Ktesio/hekma/commit/5477591))
- the second review's follow-ups recorded (to 22-1) ([21b97b5](https://github.com/Ktesio/hekma/commit/21b97b5))
- 21-6 fix round 1 recorded — the 21-5 merge, the review's verdicts, deferred work (21-6) ([fc83df3](https://github.com/Ktesio/hekma/commit/fc83df3))
- 19-4 approved for build; O1–O2 await Islam's rulings ([e49549e](https://github.com/Ktesio/hekma/commit/e49549e))
- 19-4 per-call records for Hosts (draft) ([5283707](https://github.com/Ktesio/hekma/commit/5283707))
- 23-1 approved for build; O1–O6 await Islam's rulings ([ab1cab2](https://github.com/Ktesio/hekma/commit/ab1cab2))
- 23-1 the shared Metering Proxy (draft) ([b89d951](https://github.com/Ktesio/hekma/commit/b89d951))
- Selectors on the lifecycle verbs, hekma budget, set tokens and the live un-fence; vectors 1.4.0; Unreleased banners and deferred work (21-6) ([7269c5e](https://github.com/Ktesio/hekma/commit/7269c5e))
- 22-1 approved for build; O1–O7 await Islam's rulings ([2d96652](https://github.com/Ktesio/hekma/commit/2d96652))
- 22-1 Run Keys — minting, hashing, refresh and revocation (draft) ([ef0a2f3](https://github.com/Ktesio/hekma/commit/ef0a2f3))
- the second review's follow-ups recorded; two wording fixes ([92c946e](https://github.com/Ktesio/hekma/commit/92c946e))
- 21-5 fix round 1 — change log, deferrals, the Unreleased banner (21-5) ([932fe87](https://github.com/Ktesio/hekma/commit/932fe87))
- planning ids out of the user-facing ps text (21-5) ([36ed114](https://github.com/Ktesio/hekma/commit/36ed114))
- 21-5 banners, deferred-work decisions, sprint + spec records ([c3eceb5](https://github.com/Ktesio/hekma/commit/c3eceb5))
- the round-2 and round-3 change log entries (21-3) ([d9a9602](https://github.com/Ktesio/hekma/commit/d9a9602))
- the agents-in-CI recipe sets stop explicitly (21-3) ([cf84441](https://github.com/Ktesio/hekma/commit/cf84441))
- 21-6 approved ([63dd662](https://github.com/Ktesio/hekma/commit/63dd662))
- 21-6 Selectors on every verb and hekma budget ([a623cc3](https://github.com/Ktesio/hekma/commit/a623cc3))
- Unreleased banners for Policies and the warn default (21-3) ([95dbdbd](https://github.com/Ktesio/hekma/commit/95dbdbd))
- Policies and the warn default, as shipped (21-3) ([bee2f1b](https://github.com/Ktesio/hekma/commit/bee2f1b))
- 21-5 approved ([cf4ec27](https://github.com/Ktesio/hekma/commit/cf4ec27))
- 21-5 hekma ps and Run listing ([515a525](https://github.com/Ktesio/hekma/commit/515a525))
- 21-3 approved — fold review amendments 1-3, Ask First 1-10 accepted ([77325a8](https://github.com/Ktesio/hekma/commit/77325a8))
- 21-3 Policies, the default Policy and the warn default ([c76f598](https://github.com/Ktesio/hekma/commit/c76f598))
- security review for key custody (#375) ([5495827](https://github.com/Ktesio/hekma/commit/5495827))
- security review for key custody (Epic 22) ([b5b7993](https://github.com/Ktesio/hekma/commit/b5b7993))
- align the wire fence with the control-plane pages on main ([c7345d5](https://github.com/Ktesio/hekma/commit/c7345d5))
- lead with the control plane for agent workloads (#354) ([b5c9c34](https://github.com/Ktesio/hekma/commit/b5c9c34))
- lead with the control plane for agent workloads ([65a6b37](https://github.com/Ktesio/hekma/commit/65a6b37))
- readiness gate for the control-plane pivot, with D1-D3 resolved (#353) ([949755c](https://github.com/Ktesio/hekma/commit/949755c))
- readiness gate for the control-plane pivot, with D1-D3 resolved ([d65194f](https://github.com/Ktesio/hekma/commit/d65194f))
- pivot Hekma to the control plane for agent workloads (#352) ([59af6ec](https://github.com/Ktesio/hekma/commit/59af6ec))
- pivot Hekma to the control plane for agent workloads ([25967a7](https://github.com/Ktesio/hekma/commit/25967a7))
- open Epic 20 — Adoptability (OTLP export, agents-in-CI, adapter gallery) ([b5a7506](https://github.com/Ktesio/hekma/commit/b5a7506))
- plain rust fence — the site highlighter rejects the ignore meta ([5e0d7a9](https://github.com/Ktesio/hekma/commit/5e0d7a9))
- deferred-work sweep — mark eight shipped entries resolved (#304) ([e619050](https://github.com/Ktesio/hekma/commit/e619050))
- epic-16 closeout — retrospective, tracker flip, action items (#303) ([722ca4d](https://github.com/Ktesio/hekma/commit/722ca4d))
- absolutize the banner image URL for crates.io rendering (#294) ([2f087a8](https://github.com/Ktesio/hekma/commit/2f087a8))
- update release notes for v0.11.0 (#293) ([dbc24b5](https://github.com/Ktesio/hekma/commit/dbc24b5))

### Tests

- use a placeholder home path in the table-width fixture ([05ed3b1](https://github.com/Ktesio/hekma/commit/05ed3b1))
- cover the agent-inside case and refused rows of a set's still_parked, tighten wording ([7b0101f](https://github.com/Ktesio/hekma/commit/7b0101f))
- move the breach plan's tests to a _tests.rs file ([6f48a46](https://github.com/Ktesio/hekma/commit/6f48a46))
- cite the acceptance checks the upgrade hand-over tests cover ([5317ffd](https://github.com/Ktesio/hekma/commit/5317ffd))
- cite the acceptance checks the detach and doc-slip tests cover ([88a7360](https://github.com/Ktesio/hekma/commit/88a7360))
- pin budget plan_one's ghost-run refusal (the Some(Err) arm) (#509) ([5f886e0](https://github.com/Ktesio/hekma/commit/5f886e0))
- pin the kept-on-pause upgrade's fail-closed refusals and the Selector's snapshot-first reads (#508) ([485553d](https://github.com/Ktesio/hekma/commit/485553d))
- pin plan_one's engine refusal pass-through on an ended Run ([e11a87b](https://github.com/Ktesio/hekma/commit/e11a87b))
- pin budget plan_one's ghost-run refusal (the Some(Err) arm) ([8ef7e23](https://github.com/Ktesio/hekma/commit/8ef7e23))
- pin the kept-on-pause upgrade's fail-closed refusals and the Selector's snapshot-first reads ([001a37c](https://github.com/Ktesio/hekma/commit/001a37c))
- pin the ghost breach-clear and the refused guarded write (#500) ([c4dce11](https://github.com/Ktesio/hekma/commit/c4dce11))
- keep the set act's wire-error families their own class (#501) ([8c6745e](https://github.com/Ktesio/hekma/commit/8c6745e))
- keep the set act's wire-error families their own class ([7ee5e73](https://github.com/Ktesio/hekma/commit/7ee5e73))
- pin the ghost breach-clear and the refused guarded write ([2a73b42](https://github.com/Ktesio/hekma/commit/2a73b42))
- stop the start-up retention task before counting writer jobs ([8aa3ca2](https://github.com/Ktesio/hekma/commit/8aa3ca2))
- a host that did not come up brings its serve.log into the failure ([9947599](https://github.com/Ktesio/hekma/commit/9947599))
- pin the credential, policy and Caller-gate refusal arms (#484) ([4251dda](https://github.com/Ktesio/hekma/commit/4251dda))
- pin the clear arms, the delete dry run, the default-delete refusal, the registry's open notes and the upgrade refusals (#486) ([acd0052](https://github.com/Ktesio/hekma/commit/acd0052))
- the pre-lock policy pin stops the reaper first; the exposure pin keeps the live pair on the SAME Run ([c456862](https://github.com/Ktesio/hekma/commit/c456862))
- the delete dry run's child falls back without a wire path (23-4) ([7413e3e](https://github.com/Ktesio/hekma/commit/7413e3e))
- pin the clear arms, the delete dry run, the default-delete refusal, the registry's open notes and the upgrade refusals ([0cb1e39](https://github.com/Ktesio/hekma/commit/0cb1e39))
- count writer jobs where no background producer can race ([59b2cac](https://github.com/Ktesio/hekma/commit/59b2cac))
- pin the credential, policy and Caller-gate refusal arms ([7bf2a99](https://github.com/Ktesio/hekma/commit/7bf2a99))
- point the docs-reading tests at RUST_READS_GLOBS ([74c1f5d](https://github.com/Ktesio/hekma/commit/74c1f5d))
- pin the estimate view's cumulative dollar cap and the bench resolution replay (#483) ([0bf347f](https://github.com/Ktesio/hekma/commit/0bf347f))
- pin the fanout exit mapper's AgentNotFound own-class arm (#482) ([60e6b49](https://github.com/Ktesio/hekma/commit/60e6b49))
- pin the estimate view's cumulative dollar cap and the bench resolution replay ([307633d](https://github.com/Ktesio/hekma/commit/307633d))
- pin the fanout exit mapper's AgentNotFound own-class arm ([4a4a036](https://github.com/Ktesio/hekma/commit/4a4a036))
- keep the stack test clear of the currency-format gate ([546cc12](https://github.com/Ktesio/hekma/commit/546cc12))
- run the CLI stack test on all three legs without a crate cfg ([44a9f33](https://github.com/Ktesio/hekma/commit/44a9f33))
- name the remaining ULID helpers' tail parameter for what it is ([d15a8b0](https://github.com/Ktesio/hekma/commit/d15a8b0))
- name the call-id helper's tail parameter for what it is ([132a3f1](https://github.com/Ktesio/hekma/commit/132a3f1))
- reconcile main's new tests with the shared proxy after the update from main ([93b0325](https://github.com/Ktesio/hekma/commit/93b0325))
- five cheap pins — ghost-run guard gate, every past tense, an unchanged label set, budget show's absent-cumulative and Caller lines, dollars-per-run micros text (#475) ([0e4a7ef](https://github.com/Ktesio/hekma/commit/0e4a7ef))
- give the ghost-run guard a real Run Key ([78742b1](https://github.com/Ktesio/hekma/commit/78742b1))
- tokens corruption arms and the v17 step-aside contract (#474) ([df1ee7a](https://github.com/Ktesio/hekma/commit/df1ee7a))
- show the refused outcome and require the exact corrupt-token wording ([35d976a](https://github.com/Ktesio/hekma/commit/35d976a))
- say five cents where the unpadded fraction would read fifty ([06787de](https://github.com/Ktesio/hekma/commit/06787de))
- pin what the show renderer puts on the Caller line, and when it prints one ([90e3f4b](https://github.com/Ktesio/hekma/commit/90e3f4b))
- pin that an unchanged labels PATCH still answers one result per Run ([90881e0](https://github.com/Ktesio/hekma/commit/90881e0))
- tie the past-tense pin to the lifecycle verb enum ([c57968c](https://github.com/Ktesio/hekma/commit/c57968c))
- pin the micros text where it can fail — a padded fraction ([362fd5c](https://github.com/Ktesio/hekma/commit/362fd5c))
- the item-47 Tier A cheap arms — budget show's absent-cumulative and caller-layer renders, the dollars-per-run change body, the ghost-run guard gate, past_tense's resume word, and the set-label unchanged outcome ([1edd610](https://github.com/Ktesio/hekma/commit/1edd610))
- pin that a corrupt-row refusal hands the connection back free ([f10c0ff](https://github.com/Ktesio/hekma/commit/f10c0ff))
- tokens corruption arms and the v17 step-aside contract ([668ce88](https://github.com/Ktesio/hekma/commit/668ce88))
- pin the runs.rs breach-dispatch arms — block, dollar pause, the fold, foreign Runs (#472) ([26c362f](https://github.com/Ktesio/hekma/commit/26c362f))
- pin the human list/show renders, the change/delete dry runs and the cached-rate leg (#473) ([27cc22e](https://github.com/Ktesio/hekma/commit/27cc22e))
- pin the refusal of a cached rate given on its own ([7a6db06](https://github.com/Ktesio/hekma/commit/7a6db06))
- pin what the runs.rs breach pins claim ([7f91c29](https://github.com/Ktesio/hekma/commit/7f91c29))
- pin the human list/show renders, the change/delete dry runs and the cached-rate leg ([44f7594](https://github.com/Ktesio/hekma/commit/44f7594))
- make three breach-dispatch pins say what they check ([a23c5e6](https://github.com/Ktesio/hekma/commit/a23c5e6))
- pin the dispatch fold where it shows — one pass, one diagnostic ([b515dae](https://github.com/Ktesio/hekma/commit/b515dae))
- pin the runs.rs breach-dispatch arms — block, dollar pause, the fold, foreign Runs ([1bed41e](https://github.com/Ktesio/hekma/commit/1bed41e))
- pin a Selector's budget dry run — plans each open Run, writes nothing (#471) ([defbe9f](https://github.com/Ktesio/hekma/commit/defbe9f))
- pin the registry's read-fault fail-closed arms and the name grammar (#470) ([a187a2a](https://github.com/Ktesio/hekma/commit/a187a2a))
- refuse only the delete in the delete-fault pin, name the empty case ([5884473](https://github.com/Ktesio/hekma/commit/5884473))
- plan both open Runs in the Selector dry-run pin ([e467261](https://github.com/Ktesio/hekma/commit/e467261))
- make the upgrade-list read-failure pin's claims real ([297bbb6](https://github.com/Ktesio/hekma/commit/297bbb6))
- pin a Selector's budget dry run — plans each open Run, writes nothing ([bbf5942](https://github.com/Ktesio/hekma/commit/bbf5942))
- reword the drain-owns-qualifier comment for the quiet-settle rule ([fcb649a](https://github.com/Ktesio/hekma/commit/fcb649a))
- land the late attributed pair in one write and name the drain's settle residual ([90dafbf](https://github.com/Ktesio/hekma/commit/90dafbf))
- fail loud when PyYAML is missing in CI — HEKMA_REQUIRE_YAML (#458 round 5) ([98650e6](https://github.com/Ktesio/hekma/commit/98650e6))
- pin the registry's read-fault fail-closed arms and the name grammar ([9555644](https://github.com/Ktesio/hekma/commit/9555644))
- finish the PyYAML thread — explicit CI install, Required Checks note, clean skip without it (#458 round 4) ([2d6fbae](https://github.com/Ktesio/hekma/commit/2d6fbae))
- synchronize the shrink-notice test on the drain-entry marker ([e206123](https://github.com/Ktesio/hekma/commit/e206123))
- pin the adoption fence-read and launch-generation fault arms (#459) ([9d469c6](https://github.com/Ktesio/hekma/commit/9d469c6))
- plain-word the flagged assertion labels (CodeQL cleartext-logging) (#461) ([67cc268](https://github.com/Ktesio/hekma/commit/67cc268))
- synchronize the drain-owned qualifier test on a test-only drain-entry marker ([c60e753](https://github.com/Ktesio/hekma/commit/c60e753))
- carry the captured diagnostic text in the dedupe-note assertion's failure message ([966d0c8](https://github.com/Ktesio/hekma/commit/966d0c8))
- make the upload-rider guard's PyYAML dep self-installing and document it (#458 round 3) ([9633054](https://github.com/Ktesio/hekma/commit/9633054))
- pin the routing client's state-dir refusal, autostart bound, and broken-connection arms (#384) ([beba7ec](https://github.com/Ktesio/hekma/commit/beba7ec))
- drop the adoption fault seams, keep the real-store pins ([682cc29](https://github.com/Ktesio/hekma/commit/682cc29))
- plain-word the flagged assertion labels (CodeQL cleartext-logging) ([2922092](https://github.com/Ktesio/hekma/commit/2922092))
- append-only late raw write, and pin the drain's own qualifier first-show ([b3bdf9a](https://github.com/Ktesio/hekma/commit/b3bdf9a))
- parse the upload-rider guard with yaml.safe_load ([fcb8017](https://github.com/Ktesio/hekma/commit/fcb8017))
- pin the POST client's terminal/retryable arms and the header wire forms (#386) ([22ce93f](https://github.com/Ktesio/hekma/commit/22ce93f))
- pin the manifest re-read fault arms and the drifted drain bound (#395) ([46bc951](https://github.com/Ktesio/hekma/commit/46bc951))
- make the upload-rider spread guard job-aware ([b3aa507](https://github.com/Ktesio/hekma/commit/b3aa507))
- replace the drain-window drive's fixed sleep with observed synchronization ([52fe4ba](https://github.com/Ktesio/hekma/commit/52fe4ba))
- name the refusal cases in assertion messages, not their keys ([c0df99b](https://github.com/Ktesio/hekma/commit/c0df99b))
- name the instance-less fold test for what it checks ([e7faf98](https://github.com/Ktesio/hekma/commit/e7faf98))
- take the legacy-log capture lock through cell_scope ([5d95506](https://github.com/Ktesio/hekma/commit/5d95506))
- use the engine's restrict_to_owner, not an OS cfg ([b1c0c49](https://github.com/Ktesio/hekma/commit/b1c0c49))
- write the TLS test files owner-only ([9260570](https://github.com/Ktesio/hekma/commit/9260570))
- match 21-5's coverage tests to 23-1's v18 fold and adoption ([0476540](https://github.com/Ktesio/hekma/commit/0476540))
- fault only the Run projection, not the credential revocation read ([3f28596](https://github.com/Ktesio/hekma/commit/3f28596))
- pin the readiness hold's launch-failure verdict, post-threshold propagation, and anchorless refusal (#393) ([8e84a3f](https://github.com/Ktesio/hekma/commit/8e84a3f))
- pin the cooperative resume's commit-failure remediation and the released-exit code-carrying reconcile (#385) ([2eaa9ea](https://github.com/Ktesio/hekma/commit/2eaa9ea))
- align two relaunch re-apply tests with policy resolution ([512d68e](https://github.com/Ktesio/hekma/commit/512d68e))
- recover the 95% coverage gate under Rust 1.100 (#454) ([086266f](https://github.com/Ktesio/hekma/commit/086266f))
- keep resume ids and TLS refusals out of assertion messages ([c07c3a1](https://github.com/Ktesio/hekma/commit/c07c3a1))
- tighten the coverage tests after review ([b338e3a](https://github.com/Ktesio/hekma/commit/b338e3a))
- cover the store and registry lines Rust 1.100 now counts ([4e1da79](https://github.com/Ktesio/hekma/commit/4e1da79))
- cover the supervisor lines Rust 1.100 now counts ([4976d89](https://github.com/Ktesio/hekma/commit/4976d89))
- cover the Service Host lines Rust 1.100 now counts ([99d8b91](https://github.com/Ktesio/hekma/commit/99d8b91))
- cover the CLI lines Rust 1.100 now counts ([f3f3c00](https://github.com/Ktesio/hekma/commit/f3f3c00))
- a fresh state reads no pass yet or an empty pass ([73a3fb6](https://github.com/Ktesio/hekma/commit/73a3fb6))
- skip the owner-only assertion on Windows by OsId, not cfg ([5bbab83](https://github.com/Ktesio/hekma/commit/5bbab83))
- the owner-only key-file assertion runs on Unix only ([c84e978](https://github.com/Ktesio/hekma/commit/c84e978))
- cover the recovery summary's failed-commit note ([d859e20](https://github.com/Ktesio/hekma/commit/d859e20))
- an announced Run's Lease survives a kill -9 (phase 7) ([2aaf3fa](https://github.com/Ktesio/hekma/commit/2aaf3fa))
- a kill -9 loses nothing committed before it (phase 5) ([0b9068d](https://github.com/Ktesio/hekma/commit/0b9068d))
- SM-7's auditor — no unrequested stops, across six scenarios (phase 4) ([b2102d4](https://github.com/Ktesio/hekma/commit/b2102d4))
- cover the launchd check's seam and a real launchctl read ([750f674](https://github.com/Ktesio/hekma/commit/750f674))
- a rotated host key falls back to the fingerprint; a stop reconnects to a freed Shim; the busy test takes its exit ([cf066fc](https://github.com/Ktesio/hekma/commit/cf066fc))
- Shim pause, resume, send, self-exit, a killed or busy Shim, and every launch failure; reap exited Shims ([da3a870](https://github.com/Ktesio/hekma/commit/da3a870))
- every out-of-turn request over the raw wire, the client's foreign-version and unexpected-answer paths; drop an unused helper ([e8e4c01](https://github.com/Ktesio/hekma/commit/e8e4c01))
- find the fake_agent helper under Cargo 1.100's build-dir layout (#401) ([9e2f4ac](https://github.com/Ktesio/hekma/commit/9e2f4ac))
- the binary's proxy flags, the port-squatting line, the remote guard, and two pinned fixtures ([f2ded5e](https://github.com/Ktesio/hekma/commit/f2ded5e))
- the beyond-loopback tables, TLS end to end, the host refusals and the CLI ([74a73f0](https://github.com/Ktesio/hekma/commit/74a73f0))
- a serve flag over a stored setting, end to end through the CLI ([bff8c27](https://github.com/Ktesio/hekma/commit/bff8c27))
- the hold family over the CLI and a parked call's disconnect and rerouted release ([9b1a8ac](https://github.com/Ktesio/hekma/commit/9b1a8ac))
- the hold-family routes and the CLI's refusals ([f07d68f](https://github.com/Ktesio/hekma/commit/f07d68f))
- the intake's repeat batch and the binding cap over HTTP ([84abaeb](https://github.com/Ktesio/hekma/commit/84abaeb))
- three observed-depth policy cases (79 cases, still 1.4.0) ([5f34993](https://github.com/Ktesio/hekma/commit/5f34993))
- an unknown mode on the limits route is refused ([aecc31a](https://github.com/Ktesio/hekma/commit/aecc31a))
- the cache-miss resolve and refusal, a key that cannot travel in a header, the refresher's note, non-http origins, the CLI reveal notice ([82aa345](https://github.com/Ktesio/hekma/commit/82aa345))
- home isolation, the host reveal route, a bad name on reveal; the custody tests live under a tests.rs path (embed_clean) ([4a6f76d](https://github.com/Ktesio/hekma/commit/4a6f76d))
- the TLS swap end to end, the reveal event, the CLI refusal; restrict_to_owner keeps OS cfg in backends ([520fa68](https://github.com/Ktesio/hekma/commit/520fa68))
- engine-observed tests hold their provider key; a v19 undo for the upgrade tests; loopback Host on raw proxy requests; the eligibility table ([44343d9](https://github.com/Ktesio/hekma/commit/44343d9))
- records the real proxy wrote read back by shape, from a read-only engine, with nothing secret anywhere (19-4) ([43f33ad](https://github.com/Ktesio/hekma/commit/43f33ad))
- pin the tail-drain lag arms and the serve-level stop honesty notes (#383) ([f85d33c](https://github.com/Ktesio/hekma/commit/f85d33c))
- sixteen concurrent first calls converge on one binding Run and one split Run (23-1) ([dc53d73](https://github.com/Ktesio/hekma/commit/dc53d73))
- a lowered Policy ceiling fences a wire Run within one batch window; wire Runs price by the default Policy's model Rate (23-1) ([4935382](https://github.com/Ktesio/hekma/commit/4935382))
- no-leak: a sentinel provider key and Run Key through every path never reach state files, responses, events, or (the Run Key) the upstream (23-1) ([6c1ac19](https://github.com/Ktesio/hekma/commit/6c1ac19))
- a calls store that cannot open is said and calls still meter; binding show before any host recorded a port (23-1) ([f726001](https://github.com/Ktesio/hekma/commit/f726001))
- a wire Run's usage and breach events reach the event bus (23-1) ([e41f96f](https://github.com/Ktesio/hekma/commit/e41f96f))
- wire-Run creation edges (reuse, ended identity, parent gone, held parent, nesting and breadth caps) and calls a dead host left open closed crash or recovered at the next open (23-1) ([04bf01c](https://github.com/Ktesio/hekma/commit/04bf01c))
- every hekma binding verb's --json document and the label refusals (23-1) ([6b8604d](https://github.com/Ktesio/hekma/commit/6b8604d))
- failure seams and edge paths: run_unavailable, ledger_unavailable, retried and skipped closes, SSE usage, truncated upstream, 413, proxy_busy, client disconnect (23-1) ([9e6e850](https://github.com/Ktesio/hekma/commit/9e6e850))
- the legacy root route for one pre-proxy agent (recorded, stands, refuses a / binding) and none for two (23-1) ([ae2160a](https://github.com/Ktesio/hekma/commit/ae2160a))
- the binding lifecycle through the engine facade and the /v0/bindings and /v0/proxy routes (23-1) ([a0c85f3](https://github.com/Ktesio/hekma/commit/a0c85f3))
- a child Run's key charges that Run, is refused in the API-key slot, and is refused once revoked (23-1) ([a6aa659](https://github.com/Ktesio/hekma/commit/a6aa659))
- the shared metering proxy end to end, against a recording upstream (23-1) ([c8f5697](https://github.com/Ktesio/hekma/commit/c8f5697))
- four wire-depth policy cases (block executes, pause/stop fall back), vectors stay 1.4.0 at 73 cases (23-1) ([13ec223](https://github.com/Ktesio/hekma/commit/13ec223))
- move the --metering-listen and AI-46 adoption pins to the shared proxy (23-1) ([7b9ab85](https://github.com/Ktesio/hekma/commit/7b9ab85))
- the hermes tests locate hermes_shim through the shared locator ([0ca8b53](https://github.com/Ktesio/hekma/commit/0ca8b53))
- find the fake_agent helper under Cargo 1.100's build-dir layout ([f10e123](https://github.com/Ktesio/hekma/commit/f10e123))
- name the 1200ms sibling fixture the stalled-drain comment points at ([1dd0631](https://github.com/Ktesio/hekma/commit/1dd0631))
- exact errno pin, label-loop resolver arms, range assert ([1801ad7](https://github.com/Ktesio/hekma/commit/1801ad7))
- shrink the stalled drain fixture's self-exit to 3000ms under a 2500ms tier ceiling ([6911e4b](https://github.com/Ktesio/hekma/commit/6911e4b))
- Run Keys through the embedder's blocking facade, a supervised refresh pair, and the CLI's retried external id (22-1) ([58c7db8](https://github.com/Ktesio/hekma/commit/58c7db8))
- the TCK upstream stub reads the whole request before answering (22-1) ([377d38f](https://github.com/Ktesio/hekma/commit/377d38f))
- no OS-conditional cfg in the Run Key suite; records: deferred work and the build's drift (22-1) ([5509717](https://github.com/Ktesio/hekma/commit/5509717))
- Run Keys over SSE, OTLP ignore, the refresh leg of the durability scan, the Caller block rule (22-1) ([56396e4](https://github.com/Ktesio/hekma/commit/56396e4))
- the kill guard branches on the runtime OS, not cfg (21-6) ([257e780](https://github.com/Ktesio/hekma/commit/257e780))
- the interactive gate, a child's drain refusal inside a set, too-many-runs over HTTP (21-6) ([5fa0164](https://github.com/Ktesio/hekma/commit/5fa0164))
- the select rows' listing fields; fmt after the 21-5 merge (21-6) ([7f84f52](https://github.com/Ktesio/hekma/commit/7f84f52))
- the budget job's edges, one-Run CLI targets, close and limits over a set (21-6 coverage) ([668af94](https://github.com/Ktesio/hekma/commit/668af94))
- the fan-out on the lifecycle verbs and hekma budget, refusals on every OS and per-Run acts on Unix; clippy (21-6) ([39b7ab3](https://github.com/Ktesio/hekma/commit/39b7ab3))
- set tokens over real HTTP and a selected set acting per Run; the set act plans each Run's refusal first (21-6) ([fa046dd](https://github.com/Ktesio/hekma/commit/fa046dd))
- Run verbs and limits through the Supervisor and the facade (21-6) ([51c305d](https://github.com/Ktesio/hekma/commit/51c305d))
- the budget job's money rules at store level — both dimensions, both scopes, per-reason fence, actors, scopes, config-write trigger (21-6) ([335fc56](https://github.com/Ktesio/hekma/commit/335fc56))
- the Run listing's public-facade acceptance (21-5) ([dcf8316](https://github.com/Ktesio/hekma/commit/dcf8316))
- the flat-Rate money test asserts the crossing, not the fifth event (21-3) ([34b7383](https://github.com/Ktesio/hekma/commit/34b7383))
- keep the unread-manifest fixture under an existing parent ([bf50acc](https://github.com/Ktesio/hekma/commit/bf50acc))
- the remaining round-3 coverage closes; the dead depth re-raise removed (21-3) ([fb325d3](https://github.com/Ktesio/hekma/commit/fb325d3))
- park the stalled-drain self-exit past the asserted ceiling ([055b63b](https://github.com/Ktesio/hekma/commit/055b63b))
- the round-3 coverage closes — CLI refusals and prints, the supervisor's corrupt delete, the fence lift on reload (21-3) ([e5eedd1](https://github.com/Ktesio/hekma/commit/e5eedd1))
- pin the enforcement commit-failure and degraded-fence arms (#382) ([728fab0](https://github.com/Ktesio/hekma/commit/728fab0))
- a stale instance-sourced child Rate never prices its rows (21-3) ([f7783e9](https://github.com/Ktesio/hekma/commit/f7783e9))
- the shipped vector order is frozen; the upgrade race stays quiet (21-3) ([b71321a](https://github.com/Ktesio/hekma/commit/b71321a))
- address review round 3 on the hold and settle arms ([9be6a83](https://github.com/Ktesio/hekma/commit/9be6a83))
- pin the manifest re-read fault arms and the drifted drain bound ([baf754f](https://github.com/Ktesio/hekma/commit/baf754f))
- accept either startup-death stage text and reword the spawn-order comments ([f8c979a](https://github.com/Ktesio/hekma/commit/f8c979a))
- arm the queued-start ordering on the bus and pin the engine's startup-death text ([ed0b6c1](https://github.com/Ktesio/hekma/commit/ed0b6c1))
- the show-cell pin follows the warn default; the bench numbers recorded (21-3) ([88c6240](https://github.com/Ktesio/hekma/commit/88c6240))
- the policy routes and verbs, pinned (21-3) ([63434a8](https://github.com/Ktesio/hekma/commit/63434a8))
- the Policy money tests — breach-at-once, re-arm, the per-reason fence, the upgrade drill (21-3) ([66cb0b2](https://github.com/Ktesio/hekma/commit/66cb0b2))
- gate both e2e pins on their drop notes and pin the exact retry budget ([cfe1119](https://github.com/Ktesio/hekma/commit/cfe1119))
- pin the cooperative resume's commit-failure remediation and the released-exit code-carrying reconcile ([07c593e](https://github.com/Ktesio/hekma/commit/07c593e))
- tie the state-dir refusal and held-lock timeout to their real evidence ([52a16f6](https://github.com/Ktesio/hekma/commit/52a16f6))
- pin the quiet/closed no-note legs and time the bounded stop ([e26583f](https://github.com/Ktesio/hekma/commit/e26583f))
- pin the adoption fence-read and launch-generation fault arms ([bdb0d88](https://github.com/Ktesio/hekma/commit/bdb0d88))
- pin the readiness hold's launch-failure verdict, post-threshold propagation, and anchorless refusal ([33aa671](https://github.com/Ktesio/hekma/commit/33aa671))
- pin the drain body wire forms and the run-open parent_run_id arm ([2875212](https://github.com/Ktesio/hekma/commit/2875212))
- correct the recorded-POST comment to the flush-liveness bound ([3cbae78](https://github.com/Ktesio/hekma/commit/3cbae78))
- pin the POST client's terminal/retryable arms and the header wire forms ([4dd4b4d](https://github.com/Ktesio/hekma/commit/4dd4b4d))
- make the degraded-fence and fault-seam pins decide ([cb14b2b](https://github.com/Ktesio/hekma/commit/cb14b2b))
- pin the readiness wire names, the foreign-field hints, the liveness control-char refusal, and the bracketed-host arms (#381) ([d076569](https://github.com/Ktesio/hekma/commit/d076569))
- pin the heartbeat-freeze proof's lie-detection arms (#380) ([84e72b4](https://github.com/Ktesio/hekma/commit/84e72b4))
- pin the CoverTag wire forms, the checksum sidecar line, and the story-18-4 CLI error-map arms (#377) ([aa3164a](https://github.com/Ktesio/hekma/commit/aa3164a))
- pin the config write-lock failure modes and the block refusal on an unreadable metering source (#369) ([bffb977](https://github.com/Ktesio/hekma/commit/bffb977))
- pin the file-fresh foreign-field hint text alongside its siblings ([3ee50cc](https://github.com/Ktesio/hekma/commit/3ee50cc))
- fold the never-started freeze arm into the existing pin and surface the error in the freeze-watch asserts ([a0cab21](https://github.com/Ktesio/hekma/commit/a0cab21))
- pin the routing client's state-dir refusal, autostart bound, and broken-connection arms ([ace0aa3](https://github.com/Ktesio/hekma/commit/ace0aa3))
- pin the tail-drain lag arms and the serve-level stop honesty notes ([187357c](https://github.com/Ktesio/hekma/commit/187357c))
- document the serde error-wording dependency of the variant listing ([dd284e2](https://github.com/Ktesio/hekma/commit/dd284e2))
- drop the dedup so ALL_COVERS must match 0..N exactly ([990f996](https://github.com/Ktesio/hekma/commit/990f996))
- close the ALL_COVERS membership gap with a serde-enumerated variant check ([6d88263](https://github.com/Ktesio/hekma/commit/6d88263))
- map AncestorCeilings in the exhaustive wire-form sweep ([0ac0f43](https://github.com/Ktesio/hekma/commit/0ac0f43))
- tie the CoverTag wire-form sweep to the enum with an exhaustive map ([fc3f924](https://github.com/Ktesio/hekma/commit/fc3f924))
- pin the enforcement commit-failure and degraded-fence arms ([4750a02](https://github.com/Ktesio/hekma/commit/4750a02))
- pin the readiness wire names, the foreign-field hints, the liveness control-char refusal, and the bracketed-host arms ([b1b06b0](https://github.com/Ktesio/hekma/commit/b1b06b0))
- a forced remove waits out the stop ladder; failed calls name the route ([11d9d14](https://github.com/Ktesio/hekma/commit/11d9d14))
- do not echo the TLS refusal in the mismatched-key assertion ([c4e59b4](https://github.com/Ktesio/hekma/commit/c4e59b4))
- pin the bounded command's stderr tail and the drain's pause-failure rejection (#368) ([ae46443](https://github.com/Ktesio/hekma/commit/ae46443))
- file the round-2 review nits — section placement and the sibling pointer ([2bb0f9d](https://github.com/Ktesio/hekma/commit/2bb0f9d))
- address review round 1 — exact timeout prefix, waited bound, FR-49 banner ([c453348](https://github.com/Ktesio/hekma/commit/c453348))
- address review round 1 — grace clock, pin credit, fixture docs ([e66da9a](https://github.com/Ktesio/hekma/commit/e66da9a))
- pin the heartbeat-freeze proof's lie-detection arms ([751818f](https://github.com/Ktesio/hekma/commit/751818f))
- pin the CoverTag wire forms, the checksum sidecar line, and the story-18-4 CLI error-map arms ([81c3a52](https://github.com/Ktesio/hekma/commit/81c3a52))
- pin the config write-lock failure modes and the block refusal on an unreadable metering source ([171d6a4](https://github.com/Ktesio/hekma/commit/171d6a4))
- pin the bounded command's stderr tail and the drain's pause-failure rejection ([b028fe6](https://github.com/Ktesio/hekma/commit/b028fe6))
- pin the loss-note CONTRACT, not the transport path — Windows rides a refused connect to the flush bound ([6efea5e](https://github.com/Ktesio/hekma/commit/6efea5e))
- drain failure arms + follow backlog note — +~28 targeted lines for the 95% gate ([27f8827](https://github.com/Ktesio/hekma/commit/27f8827))
- pin the exporter loop arms — lag, closed-bus fold, bounded final flush, partial rejection, eviction note ([94d9130](https://github.com/Ktesio/hekma/commit/94d9130))
- unix suite spawns short-lived children that outlive the start-time read ([71eb94a](https://github.com/Ktesio/hekma/commit/71eb94a))
- platform-honest drain outcomes — fix the windows-latest leg ([01ee8c6](https://github.com/Ktesio/hekma/commit/01ee8c6))
- stop leaking fixture processes on green runs (#329) ([fb67b19](https://github.com/Ktesio/hekma/commit/fb67b19))
- stop leaking fixture processes on green runs ([591d477](https://github.com/Ktesio/hekma/commit/591d477))
- pin the resume-before-ladder note in the sink's exact-capture flows ([2cd1bc3](https://github.com/Ktesio/hekma/commit/2cd1bc3))
- pin the fixture writer's loud panic contracts (#322) ([f47107b](https://github.com/Ktesio/hekma/commit/f47107b))
- pin the handshake-fault refusal vocabulary (#321) ([55d72b2](https://github.com/Ktesio/hekma/commit/55d72b2))
- pin the fixture writer's loud panic contracts ([083431d](https://github.com/Ktesio/hekma/commit/083431d))
- pin the remaining serve startup-refusal arms (#320) ([7623466](https://github.com/Ktesio/hekma/commit/7623466))
- untaint serve-refusal asserts flagged as cleartext logging (#319) ([9bb0499](https://github.com/Ktesio/hekma/commit/9bb0499))
- pin the control-api fields in the serve options debug render ([330ee2d](https://github.com/Ktesio/hekma/commit/330ee2d))
- cover the serve refusal, arming-failure, and sink-poison arms ([dd6de22](https://github.com/Ktesio/hekma/commit/dd6de22))
- gate the ephemeral-open strand leg on Windows (NFR-1) ([74c2c99](https://github.com/Ktesio/hekma/commit/74c2c99))
- branch the crash-adoption re-bind leg on Windows (NFR-1) ([5d6b39a](https://github.com/Ktesio/hekma/commit/5d6b39a))
- guard the --state-dir serve e2e on Windows ([0821ff8](https://github.com/Ktesio/hekma/commit/0821ff8))
- branch the remaining Windows-unreadable lock-record pins ([f055c6b](https://github.com/Ktesio/hekma/commit/f055c6b))
- pin the Windows-honest lock refusal — the live holder record is unreadable there ([121ee06](https://github.com/Ktesio/hekma/commit/121ee06))
- pin the raw-fallback fault arms on the tail read and backlog prime (#306) ([feadeb9](https://github.com/Ktesio/hekma/commit/feadeb9))
- pin the tail readers' read-failure and blank-skip contracts (#300) ([cbb037c](https://github.com/Ktesio/hekma/commit/cbb037c))
- harden the live-tailer prime pin against a slow-starting writer (#299) ([fd3f209](https://github.com/Ktesio/hekma/commit/fd3f209))
- surface the real-agent skip notes uncaptured to fd 2 (spec 16-1) (#296) ([96df2af](https://github.com/Ktesio/hekma/commit/96df2af))
- pin the raw-fallback fail-closed arms (name, blanks, permissions, corrupt parse) (#295) ([672611c](https://github.com/Ktesio/hekma/commit/672611c))

### CI

- cached, retried nextest download; coverage on cargo-llvm-cov with nextest (#491) ([3a365c9](https://github.com/Ktesio/hekma/commit/3a365c9))
- skip the Rust jobs' steps on records- and docs-only pushes (#488) ([d353240](https://github.com/Ktesio/hekma/commit/d353240))
- drop the temporary tarpaulin comparison; docs on the marker ([44c69cf](https://github.com/Ktesio/hekma/commit/44c69cf))
- do not set tarpaulin_include as a cfg in the llvm-cov job ([cc558e4](https://github.com/Ktesio/hekma/commit/cc558e4))
- drop the pull_request trigger so a PR push runs CI once (#487) ([b83a0f3](https://github.com/Ktesio/hekma/commit/b83a0f3))
- call cargo-llvm-cov as a cargo subcommand; test the fetch script ([86cbdcd](https://github.com/Ktesio/hekma/commit/86cbdcd))
- temporary workflow running old tarpaulin coverage on the same commit ([a75fb3e](https://github.com/Ktesio/hekma/commit/a75fb3e))
- cached nextest tarball with retries; coverage on cargo-llvm-cov ([81a6e78](https://github.com/Ktesio/hekma/commit/81a6e78))
- make the docs-only fast path fail safe (review fixes) ([c8d1250](https://github.com/Ktesio/hekma/commit/c8d1250))
- skip the Rust jobs' steps on records- and docs-only pushes ([e9e903e](https://github.com/Ktesio/hekma/commit/e9e903e))
- drop the pull_request trigger so a PR push runs CI once ([cb75ab4](https://github.com/Ktesio/hekma/commit/cb75ab4))
- keep artifact-service failures from redding green CI legs (#458) ([0b3ce22](https://github.com/Ktesio/hekma/commit/0b3ce22))
- unify the linux legs back to ubuntu-latest — the label is the 26.04 image now (#292) (#460) ([11c40a8](https://github.com/Ktesio/hekma/commit/11c40a8))
- anchor the green-band headroom claim to the measured 653-818s runs ([e1fced2](https://github.com/Ktesio/hekma/commit/e1fced2))
- past-tense the retired 25m fast-fail prose and reflow the matrix cross-reference ([b12a54a](https://github.com/Ktesio/hekma/commit/b12a54a))
- unify the linux legs back to ubuntu-latest — the label is the 26.04 image now (#292) ([1c20ff6](https://github.com/Ktesio/hekma/commit/1c20ff6))
- keep artifact-service failures from redding green CI legs ([a5645bf](https://github.com/Ktesio/hekma/commit/a5645bf))
- widen the read-p99 and CPU ratchet noise floors to runner jitter (#455) ([3fce65b](https://github.com/Ktesio/hekma/commit/3fce65b))
- widen the read-p99 and CPU ratchet noise floors to runner jitter ([243ddc1](https://github.com/Ktesio/hekma/commit/243ddc1))
- cap the unused nextest test group at 512 threads, not i32::MAX (#452) ([a2d9dca](https://github.com/Ktesio/hekma/commit/a2d9dca))
- cap the unused nextest test group at 512 threads, not i32::MAX ([b07a944](https://github.com/Ktesio/hekma/commit/b07a944))
- run the per-call records listing scenario as its own perf step (19-4) ([3048d4c](https://github.com/Ktesio/hekma/commit/3048d4c))
- re-run the checks (the previous runs stuck in the queue) ([6f1fcbe](https://github.com/Ktesio/hekma/commit/6f1fcbe))
- pin the epic-14 baseline to its main-history twin (7783aa4) (#366) ([0889d3c](https://github.com/Ktesio/hekma/commit/0889d3c))
- pin the epic-14 baseline to its main-history twin (7783aa4) ([171b9e4](https://github.com/Ktesio/hekma/commit/171b9e4))
- install cargo-nextest from a version+sha256-pinned release artifact (#356) ([22b1363](https://github.com/Ktesio/hekma/commit/22b1363))
- build the aarch64 macOS leg on macos-15 before the macos-14 image retirement (#363) ([67de035](https://github.com/Ktesio/hekma/commit/67de035))
- recalibrate the pinned ubuntu test-leg job timeout 15m→25m (#361) ([7871b5d](https://github.com/Ktesio/hekma/commit/7871b5d))
- build the aarch64-apple-darwin leg on macos-15 ([d827f07](https://github.com/Ktesio/hekma/commit/d827f07))
- recalibrate the pinned ubuntu test-leg job timeout 15m→25m ([6e00a01](https://github.com/Ktesio/hekma/commit/6e00a01))
- install cargo-nextest from a version+sha256-pinned release artifact ([da45a92](https://github.com/Ktesio/hekma/commit/da45a92))
- adopt the parallel-heavy nextest profile on the windows-latest leg (40m02s → 12m15s) (#351) ([3300ea6](https://github.com/Ktesio/hekma/commit/3300ea6))
- adopt parallel-heavy on windows-latest — step 40m02s -> 12m15s ([301b601](https://github.com/Ktesio/hekma/commit/301b601))
- probe the windows-latest leg with an un-serialized nextest profile ([007bc36](https://github.com/Ktesio/hekma/commit/007bc36))
- per-crate tarpaulin budgets — the engine's exit_codes suite outgrew the flat 180 s per-binary cap ([014adfc](https://github.com/Ktesio/hekma/commit/014adfc))
- per-crate tarpaulin budgets — the engine's exit_codes suite outgrew the flat 180 s per-binary cap ([4bcb24c](https://github.com/Ktesio/hekma/commit/4bcb24c))
- raise the default test-job budget to 50m for cold-cache headroom (#316) ([2273024](https://github.com/Ktesio/hekma/commit/2273024))
- contain the x86-ubuntu wedge (session quarantine) and move the linux leg to ubuntu-26.04 (#291) ([7529a83](https://github.com/Ktesio/hekma/commit/7529a83))
- make the x86-ubuntu wedge observable (step cap + post-mortem snapshot) (#290) ([5f46bde](https://github.com/Ktesio/hekma/commit/5f46bde))

### Refactors

- the scale substrate, part 2 — AD-18 named lock scopes, the store gate and the supervisor's state split (#451) ([4193880](https://github.com/Ktesio/hekma/commit/4193880))
- AD-18 step 4b, the supervisor's per-instance state ([ae16aae](https://github.com/Ktesio/hekma/commit/ae16aae))
- AD-18 step 4a, the supervisor's shared state ([49f3db1](https://github.com/Ktesio/hekma/commit/49f3db1))
- the store gate for single-call registry sites ([e5fbcef](https://github.com/Ktesio/hekma/commit/e5fbcef))
- pay the AD-17 lock debt to zero ([04fb28f](https://github.com/Ktesio/hekma/commit/04fb28f))
- AD-18 step 3, delete an Agent Home off the registry lock ([4675fcc](https://github.com/Ktesio/hekma/commit/4675fcc))
- AD-18 step 2, named lock scopes and the lock-debt ratchet ([a7a505f](https://github.com/Ktesio/hekma/commit/a7a505f))
- AD-18 Step 0 — agent_home takes no lock, log reads hold the registry only for their lookup (phase 4a) ([b9d4205](https://github.com/Ktesio/hekma/commit/b9d4205))

### Maintenance

- bump hekma to 0.12.0 — Runs, Policies, wire control and the Service Host; engine 0.12.0, adapter-api 0.3.0, adapters-hermes 0.3.0, host 0.1.0 (#561) ([02a22c0](https://github.com/Ktesio/hekma/commit/02a22c0))
- publish hekma-host 0.1.0 with v0.12.0 (Islam's go) ([6defcfd](https://github.com/Ktesio/hekma/commit/6defcfd))
- mark the item-32 intents done and import the ledger's new entries (#560) ([4a04893](https://github.com/Ktesio/hekma/commit/4a04893))
- bump hekma to 0.12.0 and hekma-adapters-hermes to 0.3.0 ([7011c1a](https://github.com/Ktesio/hekma/commit/7011c1a))
- mark the item-32 intents done and import the ledger's new entries ([a47bb01](https://github.com/Ktesio/hekma/commit/a47bb01))
- upgrade Ktesio Build to 0.0.31 (#553) ([505ec2c](https://github.com/Ktesio/hekma/commit/505ec2c))
- upgrade Ktesio Build to 0.0.31 ([d188ac1](https://github.com/Ktesio/hekma/commit/d188ac1))
- mark the item-31 intents done and import the ledger's new entries (#552) ([e989212](https://github.com/Ktesio/hekma/commit/e989212))
- mark the item-31 intents done and import the ledger's new entries ([e66a77a](https://github.com/Ktesio/hekma/commit/e66a77a))
- mark the item-30 intents done (#548) ([c589a8a](https://github.com/Ktesio/hekma/commit/c589a8a))
- mark the item-30 intents done and import the ledger's new entries ([db1eed9](https://github.com/Ktesio/hekma/commit/db1eed9))
- mark the item-29 intents done (#543) ([3bbd6d6](https://github.com/Ktesio/hekma/commit/3bbd6d6))
- mark the item-29 intents done and import the ledger's new entries ([a614a5f](https://github.com/Ktesio/hekma/commit/a614a5f))
- mark the item-28 intents done (#538) ([78523a7](https://github.com/Ktesio/hekma/commit/78523a7))
- mark the item-28 intents done and import the ledger's new entries ([ccf98a3](https://github.com/Ktesio/hekma/commit/ccf98a3))
- upgrade Ktesio Build to 0.0.27 and import the ledger's new entries (#533) ([9df0b2b](https://github.com/Ktesio/hekma/commit/9df0b2b))
- upgrade Ktesio Build to 0.0.27 and import the ledger's new entries ([032c9d5](https://github.com/Ktesio/hekma/commit/032c9d5))
- mark int-0m56ax done and cite its new id ([fbcf410](https://github.com/Ktesio/hekma/commit/fbcf410))
- settle the 72 stale Ktesio Build records (#531) ([6ea9345](https://github.com/Ktesio/hekma/commit/6ea9345))
- settle the remaining stale records on Islam's answers ([c73be23](https://github.com/Ktesio/hekma/commit/c73be23))
- confirm 39 stale records and supersede 8 changed decisions ([871648d](https://github.com/Ktesio/hekma/commit/871648d))
- upgrade Ktesio Build to 0.0.25 and re-import records (#530) ([8b0fbbc](https://github.com/Ktesio/hekma/commit/8b0fbbc))
- upgrade Ktesio Build to 0.0.25 and re-import records ([aff0734](https://github.com/Ktesio/hekma/commit/aff0734))
- mark the docs-port item 27 intents done (#529) ([7c0a48b](https://github.com/Ktesio/hekma/commit/7c0a48b))
- mark the docs-port item 27 intents done and correct one assumption ([70c7000](https://github.com/Ktesio/hekma/commit/70c7000))
- upgrade serde_json to 1.0.157 (RUSTSEC-2026-0649, -0650) (#528) ([ee21d5b](https://github.com/Ktesio/hekma/commit/ee21d5b))
- upgrade serde_json to 1.0.157 for RUSTSEC-2026-0649 and -0650 ([d43c2e8](https://github.com/Ktesio/hekma/commit/d43c2e8))
- bump dompurify from 3.4.17 to 3.5.1 in /docs (#525) ([f9874cf](https://github.com/Ktesio/hekma/commit/f9874cf))
- bump the docs-dependencies group in /docs with 6 updates (#527) ([4ed8fc4](https://github.com/Ktesio/hekma/commit/4ed8fc4))
- bump the docs-dependencies group in /docs with 6 updates ([3d42640](https://github.com/Ktesio/hekma/commit/3d42640))
- bump dompurify from 3.4.17 to 3.5.1 in /docs ([d437cd6](https://github.com/Ktesio/hekma/commit/d437cd6))
- run the Claude tiers at high effort (#519) ([6dd5d1f](https://github.com/Ktesio/hekma/commit/6dd5d1f))
- run the Claude tiers at high effort ([b0c012a](https://github.com/Ktesio/hekma/commit/b0c012a))
- mark the docs-port items 25-26 intents done, and log two CI flakes (#518) ([5464f47](https://github.com/Ktesio/hekma/commit/5464f47))
- mark the docs-port items 25-26 intents done, and log two CI flakes ([b0ce311](https://github.com/Ktesio/hekma/commit/b0ce311))
- the flaky job-count entry is resolved by the retention-stop fix ([dba6aba](https://github.com/Ktesio/hekma/commit/dba6aba))
- the retention-stop deferral lands in its own fix ([cd69fdb](https://github.com/Ktesio/hekma/commit/cd69fdb))
- update Ktesio Build to 0.0.22 and re-import the BMAD records (#511) ([51d06bc](https://github.com/Ktesio/hekma/commit/51d06bc))
- update Ktesio Build to 0.0.22 and re-import the BMAD records ([048d52b](https://github.com/Ktesio/hekma/commit/048d52b))
- close epics 19, 22, 23 and 24 with their retros (#502) ([d7a9080](https://github.com/Ktesio/hekma/commit/d7a9080))
- update Ktesio Build to 0.0.19 (#507) ([9457a6a](https://github.com/Ktesio/hekma/commit/9457a6a))
- update Ktesio Build to 0.0.19 ([ee5f007](https://github.com/Ktesio/hekma/commit/ee5f007))
- update Ktesio Build to 0.0.18 ([5eea840](https://github.com/Ktesio/hekma/commit/5eea840))
- defer the retention sink capture and the reaper panic gap ([df5fef1](https://github.com/Ktesio/hekma/commit/df5fef1))
- defer the rerouted-in-flight close and the untested upgrade cases ([4786323](https://github.com/Ktesio/hekma/commit/4786323))
- update Ktesio Build to 0.0.16 (#503) ([8b1e831](https://github.com/Ktesio/hekma/commit/8b1e831))
- update Ktesio Build to 0.0.16 ([698b92a](https://github.com/Ktesio/hekma/commit/698b92a))
- close epics 19, 22, 23 and 24 with their retros ([6e3445d](https://github.com/Ktesio/hekma/commit/6e3445d))
- records for stories 23-2 through 24-5 (the merged stack) (#492) ([3900b98](https://github.com/Ktesio/hekma/commit/3900b98))
- import the ten merged stories' records and restate them done ([9278b9e](https://github.com/Ktesio/hekma/commit/9278b9e))
- bump the docs-dependencies group in /docs with 3 updates (#480) ([ab4e3b2](https://github.com/Ktesio/hekma/commit/ab4e3b2))
- re-anchor the canonical perf baseline from main's CI leg at 5495837 ([e17121c](https://github.com/Ktesio/hekma/commit/e17121c))
- defer the duplicate run_identities index left by the 21-8 into 24-4 merge ([1bd61e3](https://github.com/Ktesio/hekma/commit/1bd61e3))
- import story 23-3's records and mark it done ([761135c](https://github.com/Ktesio/hekma/commit/761135c))
- import story 23-2's records and mark it done ([fdb1416](https://github.com/Ktesio/hekma/commit/fdb1416))
- records for stories 22-2 and 22-3 (#481) ([b04d5a0](https://github.com/Ktesio/hekma/commit/b04d5a0))
- import story 22-3's records and mark it done ([b375e99](https://github.com/Ktesio/hekma/commit/b375e99))
- import story 22-2's records and mark it done ([7695c14](https://github.com/Ktesio/hekma/commit/7695c14))
- upgrade Ktesio Build to 0.0.8 and import stories 23-1 and 19-4's records (#478) ([9662abc](https://github.com/Ktesio/hekma/commit/9662abc))
- bump the cargo-dependencies group with 3 updates (#479) ([0aaa15d](https://github.com/Ktesio/hekma/commit/0aaa15d))
- bump the docs-dependencies group in /docs with 3 updates ([c797a6d](https://github.com/Ktesio/hekma/commit/c797a6d))
- move to Ktesio Build 0.0.8 and retire Story 8.4 as history ([771a57d](https://github.com/Ktesio/hekma/commit/771a57d))
- import story 19-4's records and mark it done ([7f6dec2](https://github.com/Ktesio/hekma/commit/7f6dec2))
- bump the cargo-dependencies group with 3 updates ([8540702](https://github.com/Ktesio/hekma/commit/8540702))
- move to Ktesio Build 0.0.7 and settle its fuller import ([3a2fdc7](https://github.com/Ktesio/hekma/commit/3a2fdc7))
- upgrade Ktesio Build to 0.0.6 and import story 23-1's records ([d3c8008](https://github.com/Ktesio/hekma/commit/d3c8008))
- move Hekma's planning from BMAD to Ktesio Build (#477) ([da2b2fe](https://github.com/Ktesio/hekma/commit/da2b2fe))
- remove BMAD's scaffolding (its install under _bmad/, its skills ([32c881b](https://github.com/Ktesio/hekma/commit/32c881b))
- count "12: Durable Detach & the Production-Usable Observed ([20972f9](https://github.com/Ktesio/hekma/commit/20972f9))
- count "Story 4.1: Send input to any running agent with one ([06c4606](https://github.com/Ktesio/hekma/commit/06c4606))
- count "Story 11.7: Orchestration & review process batch" as ([a0f5f31](https://github.com/Ktesio/hekma/commit/a0f5f31))
- count "2.3: Inspect the effective config with per-value ([f9f356c](https://github.com/Ktesio/hekma/commit/f9f356c))
- count "Story 7.4: Prove the boundary and publish the crates" as ([b5c86d5](https://github.com/Ktesio/hekma/commit/b5c86d5))
- count "The wire fence — a `block` Breach Action" as done: its ([57092d9](https://github.com/Ktesio/hekma/commit/57092d9))
- count "Story 6.1: Verify Hermes Agent surfaces from primary ([63c49a3](https://github.com/Ktesio/hekma/commit/63c49a3))
- count "TCK hardening: public seams where they exist, error ([445b059](https://github.com/Ktesio/hekma/commit/445b059))
- count "Story 2.3: Inspect the effective config with per-value ([6831703](https://github.com/Ktesio/hekma/commit/6831703))
- count "Story 14.4: Verification & docs" as done: the BMAD ([424681a](https://github.com/Ktesio/hekma/commit/424681a))
- count "1.2: Register and remove Agent Instances with isolated ([12543bd](https://github.com/Ktesio/hekma/commit/12543bd))
- count "Between-commands raw-log backlog: bounded follow prime ([727db59](https://github.com/Ktesio/hekma/commit/727db59))
- count "Story 14.5: Hermes-kind deprecation path (D7 — Islam's ([d0872f8](https://github.com/Ktesio/hekma/commit/d0872f8))
- count "Story 22.1: Run Keys — minting, hashing, refresh and ([1f2ca5c](https://github.com/Ktesio/hekma/commit/1f2ca5c))
- count "Story 13.1: Close the memory.dir strip gap on the ([f30bcf2](https://github.com/Ktesio/hekma/commit/f30bcf2))
- count "Story 11.2: Config & secrets batch" as done: the BMAD ([63c1975](https://github.com/Ktesio/hekma/commit/63c1975))
- count "Adapter gallery — ten seed entries, honesty tables ([c6d19bb](https://github.com/Ktesio/hekma/commit/c6d19bb))
- count "Story 1.7: See the whole Fleet and trust it across ([c60d01f](https://github.com/Ktesio/hekma/commit/c60d01f))
- count "Story 12.4: Observed-drain durability (retro F3 fold)" as ([1254756](https://github.com/Ktesio/hekma/commit/1254756))
- count "11-6 Supervision & operations decisions — the ([9bfb740](https://github.com/Ktesio/hekma/commit/9bfb740))
- count "6-2 round-1 triage: resolve the 13 accepted review ([11839d7](https://github.com/Ktesio/hekma/commit/11839d7))
- count "1.1: Restructure into the five-crate workspace without ([c033210](https://github.com/Ktesio/hekma/commit/c033210))
- count "Freeze and publish the Adapter Contract v1" as done: its ([902996e](https://github.com/Ktesio/hekma/commit/902996e))
- count "6.2: Run the real Hermes Agent under Ktesio lifecycle" as ([4bad90c](https://github.com/Ktesio/hekma/commit/4bad90c))
- count "OTLP telemetry export (AD-21) + restore the 95% coverage ([3da4ab6](https://github.com/Ktesio/hekma/commit/3da4ab6))
- count "Subscribe to engine events with stable schemas" as done ([16ca31b](https://github.com/Ktesio/hekma/commit/16ca31b))
- count "1.6: Survive agent crashes — detection, restart policy ([f4458b1](https://github.com/Ktesio/hekma/commit/f4458b1))
- count "Story 17.3: Control API v0 (D3)" as done: the BMAD ([cc8b1f9](https://github.com/Ktesio/hekma/commit/cc8b1f9))
- count "Story 17.5: Static Linux release and the container ([7048c8c](https://github.com/Ktesio/hekma/commit/7048c8c))
- count "Event-bus resync helper + ratified subscriber-active ([258b7b0](https://github.com/Ktesio/hekma/commit/258b7b0))
- count "Story 10.2: Host-provided diagnostic sink" as done: the ([6b8bc68](https://github.com/Ktesio/hekma/commit/6b8bc68))
- count "Windows detached stdio leak fix + Linux-CI detach-e2e ([9417b7d](https://github.com/Ktesio/hekma/commit/9417b7d))
- count "Drive every capability through the library alone" as ([c857c38](https://github.com/Ktesio/hekma/commit/c857c38))
- count "AI-17: Pin workspace toolchain to 1.96.1 via ([a72ddb2](https://github.com/Ktesio/hekma/commit/a72ddb2))
- count "Story 9.2: Reposition the top-level `kt` identity to the ([fb39457](https://github.com/Ktesio/hekma/commit/fb39457))
- count "Story 1.5: Pause and resume with honest, per-OS ([75a48d0](https://github.com/Ktesio/hekma/commit/75a48d0))
- count "Story 11.6: Supervision & operations decisions" as done ([124af18](https://github.com/Ktesio/hekma/commit/124af18))
- count "1.5: Pause and resume with honest, per-OS semantics" as ([0d2fa8e](https://github.com/Ktesio/hekma/commit/0d2fa8e))
- count "Story 10.1: One test-support home for the embedding ([c83bb4f](https://github.com/Ktesio/hekma/commit/c83bb4f))
- count "11-5 Cross-platform & CI batch — Windows parity, _live ([6470ee5](https://github.com/Ktesio/hekma/commit/6470ee5))
- count "Story 2.1: Set configuration once, with deterministic ([264defd](https://github.com/Ktesio/hekma/commit/264defd))
- count "Story 17.4: Export for ephemeral hosts — the outbox and ([4971b62](https://github.com/Ktesio/hekma/commit/4971b62))
- count "Prove the boundary and publish the crates (prepare-only ([5b9aadd](https://github.com/Ktesio/hekma/commit/5b9aadd))
- count "Story 21.6: Selectors on every verb and `hekma budget` ([f9df97a](https://github.com/Ktesio/hekma/commit/f9df97a))
- count "Story 7.1: Drive every capability through the library ([bc4f9b9](https://github.com/Ktesio/hekma/commit/bc4f9b9))
- count "6.3: Govern and interact with Hermes end-to-end (UJ-1 for ([0b89a66](https://github.com/Ktesio/hekma/commit/0b89a66))
- count "11-7 Orchestration & review process batch — pins ([11b4a4c](https://github.com/Ktesio/hekma/commit/11b4a4c))
- count "Story 20.3: The adapter gallery (FR-48)" as done: the ([6726e1e](https://github.com/Ktesio/hekma/commit/6726e1e))
- count "Benchmark the performance budgets" as done: its spec's ([3795513](https://github.com/Ktesio/hekma/commit/3795513))
- count "Story 17.2: `hekma serve` — the long-running host" as ([d4b44de](https://github.com/Ktesio/hekma/commit/d4b44de))
- count "Story 11.4: Docs, docs-gate & process batch" as done: the ([9df56c7](https://github.com/Ktesio/hekma/commit/9df56c7))
- count "Story 9.1: Remove the legacy skill-manager command ([e093919](https://github.com/Ktesio/hekma/commit/e093919))
- count "2.2: Map unified config to each agent's native mechanism" ([a905280](https://github.com/Ktesio/hekma/commit/a905280))
- count "Story 18.1: Readiness probes" as done: the BMAD tracker ([ccdf4ca](https://github.com/Ktesio/hekma/commit/ccdf4ca))
- count "Story 7.5: Benchmark the performance budgets" as done ([81fb2f7](https://github.com/Ktesio/hekma/commit/81fb2f7))
- count "Story 18.5: A service-mode gateway as a manifest adapter" ([00e78b3](https://github.com/Ktesio/hekma/commit/00e78b3))
- count "Story 1.6: Survive agent crashes: detection, restart ([ee4be99](https://github.com/Ktesio/hekma/commit/ee4be99))
- count "Agents in CI — the GitHub Actions recipe and dogfood ([3994d4a](https://github.com/Ktesio/hekma/commit/3994d4a))
- count "Set the Ktesio Noncommercial-Attribution License" as ([faecede](https://github.com/Ktesio/hekma/commit/faecede))
- count "1.4: Start and stop any registered agent identically on ([3f9512e](https://github.com/Ktesio/hekma/commit/3f9512e))
- count "Static Linux release and the container recipe" as done ([292c965](https://github.com/Ktesio/hekma/commit/292c965))
- count "11-3 Memory robustness batch — memory.dir strip ([2c93059](https://github.com/Ktesio/hekma/commit/2c93059))
- count "Story 21.2: Runs as first-class entities (FR-49, FR-43 ([87a490b](https://github.com/Ktesio/hekma/commit/87a490b))
- count "Story 1.2: Register and remove Agent Instances with ([152b3c1](https://github.com/Ktesio/hekma/commit/152b3c1))
- count "Story 11.5: Cross-platform & CI batch" as done: the BMAD ([1ac3c1e](https://github.com/Ktesio/hekma/commit/1ac3c1e))
- count "The store writer and Run-scale storage" as done: its ([b452a27](https://github.com/Ktesio/hekma/commit/b452a27))
- count "Story 12.3: HTTPS upstream via vendored rustls+ring ([fa69d93](https://github.com/Ktesio/hekma/commit/fa69d93))
- count "Story 6.6: Freeze and publish the Adapter Contract v1" as ([6961eb7](https://github.com/Ktesio/hekma/commit/6961eb7))
- count "Story 20.2: Agents in CI — the GitHub Actions recipe ([8094bcf](https://github.com/Ktesio/hekma/commit/8094bcf))
- count "Story 3.2: Enforce token budgets at the runner level" as ([1d63a7b](https://github.com/Ktesio/hekma/commit/1d63a7b))
- count "2.1: Set configuration once — with deterministic ([1ee8d18](https://github.com/Ktesio/hekma/commit/1ee8d18))
- count "Story 6.2: Run the real Hermes Agent under Ktesio ([c108eed](https://github.com/Ktesio/hekma/commit/c108eed))
- count "11-2 Config & secrets batch — atomic writes, env-shadow ([64d52df](https://github.com/Ktesio/hekma/commit/64d52df))
- count "Story 5.1: Attach a managed filesystem Memory Backing" as ([a21ecef](https://github.com/Ktesio/hekma/commit/a21ecef))
- count "Story 18.3: Exit-code classes and the stable-window ([42f3dba](https://github.com/Ktesio/hekma/commit/42f3dba))
- count "Story 12.1: Detached start survives the CLI exit (AI-20 ([7c6c9f2](https://github.com/Ktesio/hekma/commit/7c6c9f2))
- count "Story 19.1: Governance conformance vectors — ([6807344](https://github.com/Ktesio/hekma/commit/6807344))
- count "Validate the contract against opencode on paper" as done ([a26d52f](https://github.com/Ktesio/hekma/commit/a26d52f))
- count "Story 11.3: Memory robustness batch" as done: the BMAD ([d5867e0](https://github.com/Ktesio/hekma/commit/d5867e0))
- count "Story 14.1: ACP transport core — the builtin `acp` kind ([f8a94f5](https://github.com/Ktesio/hekma/commit/f8a94f5))
- count "Embed clean — no TTY, no prompts, blocking facade" as ([c2663e1](https://github.com/Ktesio/hekma/commit/c2663e1))
- count "1.7: See the whole Fleet — and trust it across reboots" ([350b9d8](https://github.com/Ktesio/hekma/commit/350b9d8))
- count "Host-mode spec — the shim crate and the lock model ([3522918](https://github.com/Ktesio/hekma/commit/3522918))
- count "Story 1.1: Restructure into the five-crate workspace ([abc0707](https://github.com/Ktesio/hekma/commit/abc0707))
- count "11-1 Engine robustness batch — 11 honest-diagnostic and ([31d5c5e](https://github.com/Ktesio/hekma/commit/31d5c5e))
- count "Story 14.6: Cached tokens across the metering pipeline ([0276c76](https://github.com/Ktesio/hekma/commit/0276c76))
- count "Story 21.5: `hekma ps` and Run listing (FR-50)" as done ([aba9b29](https://github.com/Ktesio/hekma/commit/aba9b29))
- count "Story 3.3: Turn a $/1M rate into an enforced dollar cap" ([7188ced](https://github.com/Ktesio/hekma/commit/7188ced))
- count "Story 3.1: Meter self-reported usage into one durable ([b9f7360](https://github.com/Ktesio/hekma/commit/b9f7360))
- count "Story 4.3: Script against stable JSON and exit codes" as ([1782477](https://github.com/Ktesio/hekma/commit/1782477))
- count "Story 1.3: Bring any simple agent via a manifest adapter" ([7105b54](https://github.com/Ktesio/hekma/commit/7105b54))
- count "Story 2.4: Keep secrets out of everything" as done: the ([0d4cf27](https://github.com/Ktesio/hekma/commit/0d4cf27))
- count "Story 20.1: OTLP telemetry export (FR-46, AD-21)" as ([77a1f4c](https://github.com/Ktesio/hekma/commit/77a1f4c))
- count "Story 21.3: Policies, the default Policy and the `warn` ([6ec11d6](https://github.com/Ktesio/hekma/commit/6ec11d6))
- count "Control API v0 — the host's local HTTP/JSON surface" as ([dc0e75f](https://github.com/Ktesio/hekma/commit/dc0e75f))
- count "Story 19.2: The wire fence — a `block` Breach Action ([6e8797b](https://github.com/Ktesio/hekma/commit/6e8797b))
- count "Story 4.2: Attach to live output and read retained logs" ([acc57e8](https://github.com/Ktesio/hekma/commit/acc57e8))
- count "Story 9.3: Reconcile the stale architecture and ([6fe0f6d](https://github.com/Ktesio/hekma/commit/6fe0f6d))
- count "Story 3.4: Observe usage when the agent can't report it" ([10c47f4](https://github.com/Ktesio/hekma/commit/10c47f4))
- count "Story 1.4: Start and stop any registered agent ([1b38a04](https://github.com/Ktesio/hekma/commit/1b38a04))
- count "Story 21.4: One data-path owner — the CLI routes ([f222910](https://github.com/Ktesio/hekma/commit/f222910))
- count "Prove any adapter with the conformance test-kit" as done ([fd9ddf9](https://github.com/Ktesio/hekma/commit/fd9ddf9))
- count "Perf-budgets baseline trend tracking (committed baseline ([b69e30a](https://github.com/Ktesio/hekma/commit/b69e30a))
- count "Story 18.4: Cooperative pause commands and the drain ([ad75623](https://github.com/Ktesio/hekma/commit/ad75623))
- count "Export for ephemeral hosts — the outbox and log capture ([3677dd4](https://github.com/Ktesio/hekma/commit/3677dd4))
- count "Story 6.3: Govern and interact with Hermes end-to-end ([f823d4e](https://github.com/Ktesio/hekma/commit/f823d4e))
- count "Story 11.1: Engine robustness batch" as done: the BMAD ([cc851c9](https://github.com/Ktesio/hekma/commit/cc851c9))
- count "Story 17.1: Host-mode spec — the shim crate and the ([b6d8372](https://github.com/Ktesio/hekma/commit/b6d8372))
- count "record_transition-after-commit: compensate the starting ([03e49f1](https://github.com/Ktesio/hekma/commit/03e49f1))
- count "11-4 Docs & process batch — engineering patterns ([4af55c1](https://github.com/Ktesio/hekma/commit/4af55c1))
- count "Memory attach/detach × start atomicity: durable-store ([aa42444](https://github.com/Ktesio/hekma/commit/aa42444))
- count "5.2: Delegate to native memory with an explicit boundary" ([ee57cd1](https://github.com/Ktesio/hekma/commit/ee57cd1))
- count "Story 14.2: Sessions across lifetimes (D4)" as done: the ([8ab0317](https://github.com/Ktesio/hekma/commit/8ab0317))
- count "Detached continuation: run persistence, honest logs ([7079d32](https://github.com/Ktesio/hekma/commit/7079d32))
- count "Story 21.9: Bound labels — `hekma label` (FR-49, FR-60 ([d2aa815](https://github.com/Ktesio/hekma/commit/d2aa815))
- count "1.3: Bring any simple agent via a manifest adapter" as ([6fe2810](https://github.com/Ktesio/hekma/commit/6fe2810))
- count "Story 7.3: Embed clean — no TTY, no prompts, blocking ([27306aa](https://github.com/Ktesio/hekma/commit/27306aa))
- count "ACP 100%: real-agent verification for OpenCode + Hermes ([e7df0d1](https://github.com/Ktesio/hekma/commit/e7df0d1))
- count "Story 14.3: ACP usage acquisition — tiered, honest (D2 ([176ad10](https://github.com/Ktesio/hekma/commit/176ad10))
- count "Runs as first-class entities" as done: its spec's status ([79c054d](https://github.com/Ktesio/hekma/commit/79c054d))
- count "Story 12.2: Streaming usage parse (AI-47b)" as done: the ([edc0fd9](https://github.com/Ktesio/hekma/commit/edc0fd9))
- count "5.1: Attach a managed filesystem Memory Backing" as done ([f350bc7](https://github.com/Ktesio/hekma/commit/f350bc7))
- count "Story 2.2: Map unified config to each agent's native ([94b0af5](https://github.com/Ktesio/hekma/commit/94b0af5))
- count "Story 13.3: Supervisor module boundary — the split ([8a5f4d0](https://github.com/Ktesio/hekma/commit/8a5f4d0))
- count "Story 21.1: The store writer and Run-scale storage ([cc8cbf2](https://github.com/Ktesio/hekma/commit/cc8cbf2))
- count "Story 5.2: Delegate to native memory with an explicit ([072da03](https://github.com/Ktesio/hekma/commit/072da03))
- count "Story 13.2: Renegotiate the contract on the legacy start ([27b8244](https://github.com/Ktesio/hekma/commit/27b8244))
- count "Story 10.3: Event-bus resync helper + ratified ([8581f9c](https://github.com/Ktesio/hekma/commit/8581f9c))
- count "Story 3.5: Read usage and cost honestly, per instance and ([eeefb09](https://github.com/Ktesio/hekma/commit/eeefb09))
- count "One data-path owner: the CLI routes through a local ([9e0403b](https://github.com/Ktesio/hekma/commit/9e0403b))
- count "`hekma serve` — the long-running host" as done: its ([47391b5](https://github.com/Ktesio/hekma/commit/47391b5))
- count "Story 6.4: Prove any adapter with the conformance ([4133dcb](https://github.com/Ktesio/hekma/commit/4133dcb))
- count "Story 18.2: Liveness and the unresponsive failure" as ([a4c7523](https://github.com/Ktesio/hekma/commit/a4c7523))
- count "Story 7.2: Subscribe to engine events with stable ([f037704](https://github.com/Ktesio/hekma/commit/f037704))
- count "Skip-note visibility: uncaptured stderr notes for the ([41d4643](https://github.com/Ktesio/hekma/commit/41d4643))
- count "Story 6.5: Validate the contract against opencode on ([b91d9b9](https://github.com/Ktesio/hekma/commit/b91d9b9))
- import the BMAD planning records into Ktesio Build with every ([06aa480](https://github.com/Ktesio/hekma/commit/06aa480))
- bump the cargo-dependencies group across 1 directory with 7 updates (#468) ([ab4091a](https://github.com/Ktesio/hekma/commit/ab4091a))
- bump the docs-dependencies group across 1 directory with 4 updates (#466) ([fdb3dae](https://github.com/Ktesio/hekma/commit/fdb3dae))
- bump the docs-dependencies group across 1 directory with 4 updates ([c47e0c4](https://github.com/Ktesio/hekma/commit/c47e0c4))
- bump the cargo-dependencies group across 1 directory with 7 updates ([e9c3627](https://github.com/Ktesio/hekma/commit/e9c3627))
- pin rustix 1.1.6 for RUSTSEC-2026-0486 (#469) ([fd3c257](https://github.com/Ktesio/hekma/commit/fd3c257))
- pin cookie 0.18.3 for RUSTSEC-2026-0594 (#467) ([9d3f559](https://github.com/Ktesio/hekma/commit/9d3f559))
- pin rustix 1.1.6 for RUSTSEC-2026-0486 ([e0c906e](https://github.com/Ktesio/hekma/commit/e0c906e))
- pin cookie 0.18.3 for RUSTSEC-2026-0594 (audit lane arms red on main) ([44e4607](https://github.com/Ktesio/hekma/commit/44e4607))
- pin url 2.5.9 for RUSTSEC-2026-0592 (audit lane arms red on main) (#464) ([605a546](https://github.com/Ktesio/hekma/commit/605a546))
- pin url 2.5.9 for RUSTSEC-2026-0592 ([c1e0c6c](https://github.com/Ktesio/hekma/commit/c1e0c6c))
- re-anchor the canonical perf baseline from main's CI leg at 3fce65b (#457) ([be81a95](https://github.com/Ktesio/hekma/commit/be81a95))
- re-anchor the canonical perf baseline from main's CI leg at 3fce65b ([7aeeffb](https://github.com/Ktesio/hekma/commit/7aeeffb))
- bump the docs-dependencies group across 1 directory with 9 updates (#389) ([251c6ef](https://github.com/Ktesio/hekma/commit/251c6ef))
- bump the cargo-dependencies group across 1 directory with 10 updates (#444) ([10d4a41](https://github.com/Ktesio/hekma/commit/10d4a41))
- re-anchor the canonical perf baseline from main's own CI leg (#397) ([140fe4c](https://github.com/Ktesio/hekma/commit/140fe4c))
- 24-4 status after AD-18 steps 2 and 3 ([f437fa3](https://github.com/Ktesio/hekma/commit/f437fa3))
- bump the docs-dependencies group across 1 directory with 9 updates ([cf38fc4](https://github.com/Ktesio/hekma/commit/cf38fc4))
- bump the cargo-dependencies group across 1 directory with 10 updates ([3683844](https://github.com/Ktesio/hekma/commit/3683844))
- clippy over the re-validation test ([8f2775c](https://github.com/Ktesio/hekma/commit/8f2775c))
- clippy over the telemetry tests ([0ce2cab](https://github.com/Ktesio/hekma/commit/0ce2cab))
- clippy over the announce channel ([b31904c](https://github.com/Ktesio/hekma/commit/b31904c))
- 22-1 built — gates green, self-review and mutation checks recorded (22-1) ([da460f7](https://github.com/Ktesio/hekma/commit/da460f7))
- 22-1 Run Keys in progress (22-1) ([4fd2753](https://github.com/Ktesio/hekma/commit/4fd2753))
- 21-6 fix round 1 gates and coverage recorded (21-6) ([0c49743](https://github.com/Ktesio/hekma/commit/0c49743))
- 21-6 gates, coverage and the primary self-review recorded ([5d7649f](https://github.com/Ktesio/hekma/commit/5d7649f))
- 21-5 in review (PR #398) ([82b01fe](https://github.com/Ktesio/hekma/commit/82b01fe))
- re-anchor the canonical baseline from main's own CI leg ([2893869](https://github.com/Ktesio/hekma/commit/2893869))
- 21-5 in-progress (spec + sprint status) ([984fc61](https://github.com/Ktesio/hekma/commit/984fc61))
- 21-3 in review; 21-9 done (#391) ([b99504a](https://github.com/Ktesio/hekma/commit/b99504a))
- 21-9 gates and coverage recorded ([4d1b85e](https://github.com/Ktesio/hekma/commit/4d1b85e))
- 21-9 in review ([23a8d14](https://github.com/Ktesio/hekma/commit/23a8d14))
- 21-2 and 21-4 done (PRs #376, #378) (#379) ([96ef84e](https://github.com/Ktesio/hekma/commit/96ef84e))
- 21-2 done too — Runs as first-class entities (PR #376) ([3b3f856](https://github.com/Ktesio/hekma/commit/3b3f856))
- 21-4 done — the CLI routes through a Service Host (PR #378) ([efd9074](https://github.com/Ktesio/hekma/commit/efd9074))
- 21-4 in review — gates and coverage recorded ([82559d3](https://github.com/Ktesio/hekma/commit/82559d3))
- bump the cargo-dependencies group with 4 updates (#371) ([8ead5ec](https://github.com/Ktesio/hekma/commit/8ead5ec))
- bump the docs-dependencies group in /docs with 4 updates (#372) ([84f73fd](https://github.com/Ktesio/hekma/commit/84f73fd))
- 21-1 done — the store writer merged (PR #362) (#374) ([dae2525](https://github.com/Ktesio/hekma/commit/dae2525))
- 21-1 done — the store writer merged (PR #362) ([64f1a3b](https://github.com/Ktesio/hekma/commit/64f1a3b))
- bump the docs-dependencies group in /docs with 4 updates ([2db27e8](https://github.com/Ktesio/hekma/commit/2db27e8))
- bump the cargo-dependencies group with 4 updates ([b455b49](https://github.com/Ktesio/hekma/commit/b455b49))
- untrack build output committed under deprecated/, bump shim rustls to 0.23.46 (#355) ([bcd007b](https://github.com/Ktesio/hekma/commit/bcd007b))
- 19-2 done — the wire fence merged (PR #358) (#360) ([6605985](https://github.com/Ktesio/hekma/commit/6605985))
- 19-2 done — the wire fence merged (PR #358) ([401e4bd](https://github.com/Ktesio/hekma/commit/401e4bd))
- update BMAD Method 6.11.0 -> 6.12.4 (#357) ([f0c35b3](https://github.com/Ktesio/hekma/commit/f0c35b3))
- 19-2 in review (PR #358) ([83befe6](https://github.com/Ktesio/hekma/commit/83befe6))
- update BMAD Method 6.11.0 -> 6.12.4 ([6148407](https://github.com/Ktesio/hekma/commit/6148407))
- bump the docs-dependencies group across 1 directory with 5 updates (#350) ([5ea2f3d](https://github.com/Ktesio/hekma/commit/5ea2f3d))
- untrack build output committed under deprecated/, bump shim rustls ([7654e0e](https://github.com/Ktesio/hekma/commit/7654e0e))
- 20-2 done — the agents-in-CI recipe merged (PR #341) (#345) ([93f23b0](https://github.com/Ktesio/hekma/commit/93f23b0))
- bump the docs-dependencies group across 1 directory with 5 updates ([d990fb0](https://github.com/Ktesio/hekma/commit/d990fb0))
- bump the cargo-dependencies group with 4 updates (#348) ([3d21069](https://github.com/Ktesio/hekma/commit/3d21069))
- bump the cargo-dependencies group with 4 updates ([a34e3e3](https://github.com/Ktesio/hekma/commit/a34e3e3))
- epic-20 closeout — spec flips, changelog banners, telemetry probe pin (AI-72/AI-74) ([ed02a8a](https://github.com/Ktesio/hekma/commit/ed02a8a))
- close epic 20 — the Adoptability retrospective ([3d221da](https://github.com/Ktesio/hekma/commit/3d221da))
- 20-2 done — the agents-in-CI recipe merged (PR #341) ([abec65a](https://github.com/Ktesio/hekma/commit/abec65a))
- bump zod from 4.6.5 to 4.6.7 in /docs (#343) ([97ac7e1](https://github.com/Ktesio/hekma/commit/97ac7e1))
- bump zod from 4.6.5 to 4.6.7 in /docs ([7ca0f8f](https://github.com/Ktesio/hekma/commit/7ca0f8f))
- bump dompurify from 3.4.16 to 3.4.17 in /docs (#323) ([da030c9](https://github.com/Ktesio/hekma/commit/da030c9))
- exclude the engine's example harnesses from the coverage denominator (#324) ([f6e295c](https://github.com/Ktesio/hekma/commit/f6e295c))
- close epic 17 — all five stories merged, retro skipped by maintainer (#325) ([7e319a4](https://github.com/Ktesio/hekma/commit/7e319a4))
- close epic 17 — all five stories merged, retro skipped by maintainer ([0f4d435](https://github.com/Ktesio/hekma/commit/0f4d435))
- exclude the engine's example harnesses from the coverage denominator ([525684b](https://github.com/Ktesio/hekma/commit/525684b))
- bump dompurify from 3.4.16 to 3.4.17 in /docs ([2efe023](https://github.com/Ktesio/hekma/commit/2efe023))
- bump the docs-dependencies group in /docs with 7 updates (#308) ([f2045c6](https://github.com/Ktesio/hekma/commit/f2045c6))
- bump the cargo-dependencies group with 4 updates (#307) ([8993c08](https://github.com/Ktesio/hekma/commit/8993c08))

### Other Changes

- no agent work on the per-call read for a Run with no agent ([d39928d](https://github.com/Ktesio/hekma/commit/d39928d))
- import the PRD per FR with ktb 0.0.16, retire the hand split ([c74e110](https://github.com/Ktesio/hekma/commit/c74e110))
- close the CI speed-up intent and re-check its assumptions (#493) ([d670b98](https://github.com/Ktesio/hekma/commit/d670b98))
- close the CI speed-up intent and re-check its assumptions ([b1686a7](https://github.com/Ktesio/hekma/commit/b1686a7))
- 24-5: otlp-metrics v2 — depth, Policy and labels, exemplars, https collectors (draft) (#412) ([c01f4fc](https://github.com/Ktesio/hekma/commit/c01f4fc))
- 22-5: the metering proxy beyond loopback, over TLS and a credential (draft) (#411) ([2db62af](https://github.com/Ktesio/hekma/commit/2db62af))
- 21-8: the identity-header switch and Hekma in front of a gateway (draft) (#410) ([a62284a](https://github.com/Ktesio/hekma/commit/a62284a))
- 23-4: wire hold, release, reroute and reject (draft, partial) (#409) ([4244322](https://github.com/Ktesio/hekma/commit/4244322))
- one statement for a proxied call's activity note (23-2) ([a8e8edb](https://github.com/Ktesio/hekma/commit/a8e8edb))
- pace the --proxy scenario to a fixed offered rate ([17acf65](https://github.com/Ktesio/hekma/commit/17acf65))
- rustfmt layout for the wording assertion ([a0efbf7](https://github.com/Ktesio/hekma/commit/a0efbf7))
- set TCP_NODELAY on the upstream hop too ([242f972](https://github.com/Ktesio/hekma/commit/242f972))
- wire dispositions — schema v22, the verb job and the facade ([b7ab827](https://github.com/Ktesio/hekma/commit/b7ab827))
- docs+tests: announce and Leases — docs, records and the remaining tests ([2810570](https://github.com/Ktesio/hekma/commit/2810570))
- engine side of 22-2 in progress; hekma-host wire.rs still lacks EngineError::Custody (GLM stopped at its weekly limit) ([80bbc4f](https://github.com/Ktesio/hekma/commit/80bbc4f))
- perf-budgets --calls-seed, the per-call listing gates (19-4) ([a707c36](https://github.com/Ktesio/hekma/commit/a707c36))
- 19-4 host routes for the per-call records (delegate stopped at the GLM quota) ([d999ac5](https://github.com/Ktesio/hekma/commit/d999ac5))
- perf-budgets --proxy, the shared metering proxy's added latency gate (23-1) ([54fa9a2](https://github.com/Ktesio/hekma/commit/54fa9a2))
- wire credential issue, one credential-body parser, proxy-wire table and revoked-set tests (23-1) ([ff9956a](https://github.com/Ktesio/hekma/commit/ff9956a))
- engine clippy-clean; one ULID mint and CROCKFORD, a MSRV-safe test countdown (23-1) ([c83be0f](https://github.com/Ktesio/hekma/commit/c83be0f))
- shared proxy wiring, the binding facade and test fixes; 2 tests and 8 clippy errors left (23-1) ([c19dd2f](https://github.com/Ktesio/hekma/commit/c19dd2f))
- fold the Run rollup by run id alone, instance-less Runs included (23-1) ([cbd45a1](https://github.com/Ktesio/hekma/commit/cbd45a1))
- the hk_pxy_ proxy-access credential class (23-1) ([7fe02c4](https://github.com/Ktesio/hekma/commit/7fe02c4))
- rustfmt the stub's Content-Length test (22-1) ([92c9cda](https://github.com/Ktesio/hekma/commit/92c9cda))
- the Fleet batches its Policy facts; the bus boxes the Policy event (21-3) ([00a8ba0](https://github.com/Ktesio/hekma/commit/00a8ba0))
- one snapshot per Policy resolution; Fleet reads its config once (21-3) ([53f0fe8](https://github.com/Ktesio/hekma/commit/53f0fe8))
- Policies — resolver, schema v15, upgrade, enforcement seam (21-3, in progress) ([f1cc0c6](https://github.com/Ktesio/hekma/commit/f1cc0c6))
- merge main (6605985) into ci/test-timeout-recalibration Co-Authored-By: Heronis <345158142+heronis-run@users.noreply.github.com> ([12ecdf9](https://github.com/Ktesio/hekma/commit/12ecdf9))
- the rebuilt stack base (#334: main merged in + boundary/Windows/ai44 repairs) into 18-5 Co-Authored-By: Heronis <345158142+heronis-run@users.noreply.github.com> ([d2c342f](https://github.com/Ktesio/hekma/commit/d2c342f))
- main (post-#332/#333/#337) into the epic-18/19-1 stack base ([48def88](https://github.com/Ktesio/hekma/commit/48def88))
- Open Epic 20: Adoptability — OTLP telemetry export, agents-in-CI recipe, adapter gallery (#337) ([ba267b4](https://github.com/Ktesio/hekma/commit/ba267b4))
- Drop retired names from user-facing text, probe the docs sitemap, rewrite the README (#330) ([de006cf](https://github.com/Ktesio/hekma/commit/de006cf))
- measure the engine under host-mode concurrency + host-mode decision proposal (17-1) (#310) ([bbd94e5](https://github.com/Ktesio/hekma/commit/bbd94e5))
- land the hosted-platform-readiness correct-course (epics 17-19) + the 15-17 → 17-19 renumber (#305) ([ae6adbf](https://github.com/Ktesio/hekma/commit/ae6adbf))
- stream the follow prime's backlog scan in bounded chunks (#301) ([6a8af26](https://github.com/Ktesio/hekma/commit/6a8af26))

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
