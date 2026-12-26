# Changelog

All notable changes to Hekma (Ktesio through v0.7.0) are generated from git history when a version tag is published.

Release automation updates this file with a pull request after each `vMAJOR.MINOR.PATCH` tag.

> **Unreleased — declarative GitOps fleet (`hekma.toml` / `hekma apply`), HMAC alerting sinks, Control API GA hardening (`/healthz`, `/readyz`, RBAC, CORS, logs), ACP-in-Shim stdout streaming, and GA graduation of Key Custody and Shim/Handoff.**
>
> Announced ahead of the release that ships it:
>
> - **Declarative Fleet & Alerting (`hekma.toml`):** `hekma serve --config hekma.toml` and `hekma apply -f hekma.toml [--dry-run] [--json]` (`POST /v0/apply`) idempotently reconcile Policies, Bindings, and Agent Instances with bounded `pre_start` / `pre_stop` hooks; async webhook, Slack, and Discord alerting sinks with `ring::hmac` HMAC-SHA256 signing (`X-Hekma-Signature-256`) and optional `--notify-desktop` OS alerts.
> - **Control API GA Hardening & Remote Logs:** Unauthenticated `GET /healthz` and `GET /readyz` probes (default-on per Ruling A4; opt-out via `--no-health-unauthenticated`), read-only (`--ro-bearer-secret`) and label-scoped (`--scoped-bearer-secret`) bearer tokens, `--cors-origin` allowlist + `OPTIONS` preflight, strict `400 unknown-query-param` validation on `/v0/runs` and `/v0/events`, explicit 2 MiB body limit with JSON-enveloped `413 payload-too-large` (closes #462), `GET /v0/instances/{name}/logs` (wired into `hekma top --host`), and dollar burn-rate + ETA enrichment in `?include=rate`.
> - **ACP-in-Shim & GA Graduation:** Additive `subscribe_stdout` push frames with 4 MiB reconnect ring buffer in the Unix Shim; Key Custody and Shim/Handoff graduated to GA default-on on Unix (`HEKMA_SHIM=0` / `--no-handoff` opt-out); fixed #476 (`created` RunEvent now carries resolved `policies`) and #490 (`ops::view` validates stored `instance` names and refuses corrupt rows with `StoreError::CorruptRow`).

> **Unreleased — rolling time-window & binding caps (schema v34), opt-in pricing catalog, tiered rates, pre-flight spend reservation, and complete OTLP observability.**
>
> Announced ahead of the release that ships it:
>
> - **Rolling Budgets & Binding Caps (Schema v34):** UTC `hourly` / `daily` / `monthly` token and dollar budget scopes plus binding-level cumulative ceilings (`usage_window_rollups`, `policy_window_limits`), exposed via `budget.tokens.{hourly,daily,monthly}`, `budget.dollars.{hourly,daily,monthly}`, `hekma policy create|change --tokens-{hourly,daily,monthly} --dollars-{hourly,daily,monthly} --binding-{tokens,dollars}-cumulative`, and Control API `/v0/policies/{name}/window-limits` + `/v0/window-usage`.
> - **Opt-In Pricing Catalog & Rate Tiers:** Versioned built-in pricing catalog (`2026-12`) loaded explicitly via `hekma policy load-catalog default builtin [--overwrite] [--dry-run]` (`POST /v0/policies/{name}/load-catalog`, `estimate_label = "catalog"`; default Policy stays empty per AD-8), prefix/family model resolution (`claude-sonnet-4-5-20260901` → `claude-sonnet-4`), optional `cache_write` and `reasoning` rate tiers (`--rate-cache-write`, `--rate-reasoning`), and opt-in `budget.strict_reservation` pre-flight spend reservation.
> - **OTLP & `/v0/telemetry`:** Live ordinary-usage `hekma.usage.cost` deltas (with `hekma.estimate_state`), `gen_ai.client.operation_duration` histogram from proxy latency, reconciled cost export (`estimate_state="reconciled"`), `hekma.calls.held` and `hekma.calls.disposition` counters, `GET /v0/telemetry` exporter health endpoint, and optional `--otlp-spool-dir <DIR>` bounded 16 MiB disk ring-spool.

> **Unreleased — store-scale optimizations (schema v33, in-memory fold→eval, batched reads, LRU calls cache, bounded writer) and zero-downtime control plane resilience.**
>
> Announced ahead of the release that ships it:
>
> - **Store Scale (Schema v33):** in-memory fold→eval handoff passes freshly folded rollups, Run chain, and cached resolutions from `insert_usage_with_rollups` directly into `evaluate()`; same-batch `open_calls` coalescing skips redundant `CallStart` writes for sub-250 ms proxied calls; candidate-first Lease sweeper skips `PARKED_RUNS_SQL` and `KEPT_FROM_BELOW_SQL` when zero silent/due Runs exist (backed by partial indexes `idx_runs_open_parent` and `idx_runs_open_silent`); `Engine::fleet()` and `listing::assemble()` collapse N+1 reads into O(1) bulk `json_each` queries plus mtime-validated `effective_config` / `metering_source` caches.
> - **Calls Reader, Bounded Writer & Batched OTLP:** engine-owned 16-connection LRU `CallsSegmentCache` (`PRAGMA cache_size = -512`) and ULID timestamp segment routing in `read_call`; bounded `StoreWriter` (`sync_channel(8192)`) with off-writer exponential-backoff close retries and automatic rollover-detach healing; additive `Engine::ingest_telemetry_batch` committing multi-identity OTLP batches in one transaction; refcounted `Bytes` payloads in `OtlpClient`.
> - **Control Plane Resilience:** fatal engine & Control API health watchdogs in `hekma-host` prevent zombie hosts; 30 s / `SIGHUP` live hot-reload for `--bearer-secret`, Control API & Proxy TLS certificates (`ReloadableCertResolver`), and OTLP `secret:NAME` headers; per-instance cancellable pending restarts (`stop` cancels pending backoff restarts), ±20% production backoff jitter, and sliding-window recycle-rate breaker (>10 `RestartRequested` recycles in 60 s); `hekma events` auto-reconnect with `Last-Event-ID` (`--no-reconnect` opt-out) + socket receive timeout; `hekma top --host` live `--bearer-secret` refresh on `401`.

> **Unreleased — off-lock agent stops, parallel fleet shutdown drain, concurrent off-lock liveness probes, O(1) shared adaptive log tailer, and shared Shim reaper.**
>
> Announced ahead of the release that ships it:
>
> - **Concurrency & Scale (AD-18 Lock Split):** `Engine::stop` and `Engine::remove` now drop both global `registry` and `supervisor` locks across the blocking `backend.stop` ladder (guarding in-flight stops via `stopping_in_flight`), preventing slow agent stops from stalling concurrent `fleet()`, `show()`, and lifecycle operations.
> - **Parallel Fleet Shutdown Drain:** `Engine::shutdown` fans out live agent stops concurrently via `JoinSet` (bounded concurrency 64) while preserving deterministic fleet-ordered `DrainOutcome` reporting, draining N slow agents in ~`1 × stop_window` instead of `N × stop_window`.
> - **Concurrent Off-Lock Liveness Probes:** Declared `[liveness]` probes in the crash reaper now evaluate concurrently off-lock (bounded parallelism 32) before applying window decisions under lock.
> - **O(1) Thread Footprint:** Replaced per-agent OS log-tailer threads with a single portable, OS-cfg-free `SharedLogTailer` caching open file handles with per-instance adaptive cadence (`20 ms` active → `250 ms` idle, 0% CPU when empty), and replaced per-Shim reaper threads with a single `SharedShimReaper`.

> **Unreleased — native `--kind claude` adapter, provider-aware `--kind acp`, interactive ACP approvals, multi-app `--open`, readable logs, and `hekma agent chat`.**
>
> Announced ahead of the release that ships it:
>
> - **Added: first-party `--kind claude` adapter (`claude` CLI `stream-json`):** supervises Claude Code directly (`claude -p --input-format stream-json --output-format stream-json --verbose`) with `ANTHROPIC_BASE_URL` / `ANTHROPIC_API_KEY`, automatic `--resume <session_id>` persistence, self-reported usage capture, and `--open` support — zero third-party wrapper required. Configurable executable via `claude.command`.
> - **Added: provider-format & subscription metering for `--kind acp`:** `provider.format = openai|anthropic|gemini` maps `provider.upstream` and `provider.api_key` to `OPENAI_*`, `ANTHROPIC_*`, or `GOOGLE_GEMINI_BASE_URL` / `GEMINI_API_KEY`. With `provider.custody = off`, `provider.upstream` alone now enables `engine-observed` proxy metering without requiring `provider.api_key` (supporting OAuth / subscription agents).
> - **Hardened ACP Transport:** configurable `acp.handshake_timeout_secs` (1..=300, default 15) with optional `authenticate` fallback when `initialize` advertises `authMethods`; `_auth/status_update` PII frames are scrubbed before persisting `agent.log`; sanitized JSON-RPC error messages surface in diagnostics; `session/prompt` result `usage` fields feed `KTESIO_USAGE` when not proxy-metered.
> - **Added: interactive ACP permission approvals (`acp.permission_mode = ask`):** parks `session/request_permission` requests in a bounded timeout-enforced `ApprovalRegistry` (`acp.permission_timeout_secs`, default 120) exposed via `Engine::list_pending_approvals` / `decide_approval`, `GET /v0/approvals`, `POST /v0/approvals/{id}/decide`, `hekma agent approvals`, and `hekma agent approve <id> --allow|--deny [--always]`.
> - **Added: multi-app `--open`, human-readable `agent logs`, and `hekma agent chat`:** `hekma agent start <name> --open` now supports `opencode`, `claude`, `codex`, `gemini`, `aider`, `goose`, and `hermes` via `OpenAppProfile`; `hekma agent logs` decodes ACP JSON-RPC and Claude `stream-json` lines by default (`--raw` prints verbatim); `hekma agent chat <name>` provides a turn-by-turn terminal REPL with inline approval prompts.

> **Unreleased — streaming SSE relay, HTTP/2 upstream pooling, and multi-provider usage parsing.**
>
> Announced ahead of the release that ships it:
>
> - **Metering Proxy (Streaming SSE & HTTP/2):** Server-Sent Events (`text/event-stream`) responses now stream incrementally chunk-by-chunk as frames arrive (`<1ms` chunk-1 TTFT, O(1) memory) instead of buffering the full response body before forwarding. HTTP/2 ALPN multiplexing is enabled on the upstream `hyper-rustls` client (pure-Rust `h2`, single `rustls`+`ring` TLS stack).
> - **Custody Streaming Security:** custodied SSE streams redact raw, JSON-escaped, and percent-encoded secret variants through a bounded sliding-window redactor (`SlidingRedactor`) that catches secrets split across arbitrary chunk boundaries without double-redacting mask substrings; compressed (`Content-Encoding != identity`) responses under custody are refused with `502` rather than relayed uninspectable.
> - **Multi-Provider Usage Parsing:** incremental `SseUsageTap` and JSON response parsers now extract `(input, output, cached)` tokens and model names across OpenAI Chat Completions, OpenAI Responses (`/v1/responses`, `input_tokens_details.cached_tokens`), Anthropic Messages (`message_start` + `message_delta`, normalized to the input-inclusive invariant), and Google Gemini (`usageMetadata` including `thoughtsTokenCount` + `cachedContentTokenCount` and `modelVersion`), including partial usage capture on mid-stream client disconnect.

> **Unreleased — proxy hot-path speedups, hard timeouts, ACP & reaper hardening, and live CLI fixes.**
>
> Announced ahead of the release that ships it:
>
> - **Performance (Metering Proxy, Store & CLI):** single-pass JSON/SSE request and response inspection (skipping full DOM re-serialization on non-streaming calls and pre-filtering SSE frames without usage), zero-allocation fast-path in custody secret redaction, event-driven `<1ms` hold release via `SnapshotPublisher` notifications (replacing 50 ms polling), 2-tier `Layered` delta compaction (`O(delta)` instead of cloning the full base map on small seals), `PRAGMA calls.synchronous = NORMAL` + `PRAGMA temp_store = MEMORY` + `prepare_cached` on the calls ledger, `PRAGMA data_version` gating for idle policy cache ticks, current-thread Tokio runtime for `Engine::open_read_only`, HTTP/1.1 keep-alive pooling in `HostClient`, and `O(N)` `HashSet` merge in `hekma top`.
> - **Resilience (Proxy, ACP, Supervisor & OTLP):** hard request/upstream/response timeouts plus bounded connection semaphore and accept-error backoff on the metering proxy; ACP `route_response` ID matching fix, 16 MiB stdout line cap, decoupled bounded reply writer thread, and 20-denial per-turn permission storm breaker; spawn-record-before-startup-watch durability plus `adopt_orphans` reconciliation of stuck `starting`/`stopping` rows; OTLP HTTP `502` and transient transport retry classification with jittered backoff and `Retry-After` support.
> - **CLI:** `hekma policy show` and `policy list` now display configured cached-input rates (`cached_micros_per_1m`), and `hekma agent show` / `agent list` passively overlay live `acp_context_usage` (and updated `usage_gap`) from a running local Service Host without auto-starting one. Existing `--json` schemas and exit codes are unchanged.

> **Unreleased — `--cwd`, `--proxy-upstream-ca-file`, private-network HTTP custody opt-in, leased `--open` child Runs, and log/WAL ceilings.**
>
> Announced ahead of the release that ships it:
>
> - **Added: `cwd` config key and `--cwd <DIR>` on `hekma agent register` and `hekma agent start`** so an agent launches in a chosen project directory instead of its Agent Home (forwarded to child `working_dir`, ACP `session/new` / `session/load`, and `hekma agent start --open`). Relative paths passed to `--cwd` resolve against the CLI's current directory; `config set cwd` requires an absolute path; missing or non-directory paths are refused cleanly before transitioning to `starting`.
> - **Added: `--proxy-upstream-ca-file <PEM>` on `hekma serve` and `hekma-host`** trusts extra private/Tailscale CA roots alongside `webpki-roots` for outbound metering proxy HTTPS connections, validated up front (exit `2` on unreadable, empty, or corrupt certificates).
> - **Changed: key custody validates origin schemes at start time** (refusing plain HTTP up front instead of `400 bad_target` at call time), with an explicit per-secret `[custody.NAME] allow_insecure_http = true` opt-in restricted strictly to loopback, RFC 1918 private IPs, Tailscale CGNAT (`100.64.0.0/10`), and IPv6 ULA/link-local addresses (public IPs and external domains are always refused over HTTP). Active private-HTTP custody is recorded as `insecure-http-custody` and surfaced on start.
> - **Added: optional `lease_secs` (15–3600) on `POST /v0/runs` and heartbeat-renewed 60 s Leases on `--open` child Runs** (renewed every 20 s using the child Run's own Run Key under AD-20 and woken immediately on exit).
> - **Added: disk and WAL ceilings** — 10 MiB × 3 rotation for `serve.log` and `breaches.log`, `PRAGMA journal_size_limit = 67108864` (64 MiB), and periodic `PRAGMA wal_checkpoint(PASSIVE)` during retention passes.
> - **Engine surface:** additive (`Engine::open_with_options_and_upstream_ca`, `Engine::open_child_run_leased_as`, `Blocking::open_child_run_leased_as`). Existing `--json` documents and exit codes are unchanged.

> **Unreleased — `hekma agent start <name> --open` opens the agent's own app (starting with opencode).**
>
> Announced ahead of the release that ships it:
>
> - **Added: `--open` on `hekma agent start <name>`** starts the agent under the local Service Host and opens its own interactive app on the same session, starting with `opencode` (`<acp.command> --standalone --session <session_id> <agent_home>`). Model calls keep routing through Hekma's metering proxy (`OPENAI_BASE_URL`) and count toward the agent's Usage Ledger and budgets. Under key custody (default), Hekma opens a short-lived child Run, gives the app that child's Run Key in `OPENAI_API_KEY` and `HEKMA_RUN_KEY` (never the real provider key), strips ambient provider variables, and closes the child Run when the app exits so its key is revoked immediately. When the app exits, the agent stays running under the Service Host (`hekma agent stop <name>`).
> - **Pre-flight refusals start nothing:** `--open` on an unsupported agent exits `5` (`hekma::agent::open_unsupported`), without a terminal or under `CI` exits `2` (`hekma::agent::open_needs_terminal`), and conflicts with `--detach`, `--follow` and `--json` (exit `2`). If launching or running the app fails after start, it exits `1` (`hekma::agent::open_failed`) and names the running host pid.
> - **Added (Control API & Engine):** `POST /v0/instances/{name}/start` carries additive `run_id` and `acp_session_id` on its read-back (`GET /v0/instances/{name}` and CLI `--json` documents are unchanged); `Engine::acp_session_id` and `Engine::reveal_pass_through_secrets` are additive.

> **Unreleased — the `acp` kind delivers `provider.api_key` as `OPENAI_API_KEY`.**
>
> Announced ahead of the release that ships it:
>
> - **Changed: `BuiltinAcp` maps `provider.api_key` to `OPENAI_API_KEY`.** Setting `provider.api_key = secret:NAME` on an `acp` agent now delivers its launch Run Key in `OPENAI_API_KEY` under key custody (default), or the resolved provider key when `provider.custody` is `off`, so metered `acp` agents no longer need a duplicate `agent.OPENAI_API_KEY` pass-through. When `provider.api_key` is unset, `OPENAI_API_KEY` is untouched. When it is set, Hekma's value replaces any `OPENAI_API_KEY` inherited from the environment. `docs/adapters/opencode.md` simplifies its metering recipe accordingly.
> - **Unchanged:** `--json` documents, exit codes, and `acp` agents that do not set `provider.api_key`.

> **Unreleased — register an agent in one command, and `hekma agent kinds`.**
>
> Announced ahead of the release that ships it:
>
> - **Added: `--command`, `--args` and `--set KEY=VALUE` on `hekma agent register`.** `hekma agent register coder --command opencode --args acp` replaces a `register` and two `config set`s; `--command` alone means `--kind acp`. The config is written with the registration as one step: if any entry is refused, or two would overwrite each other, nothing is registered. Only the keys are printed, never a value. `docs/adapters/` now shows the one-line form for every agent.
> - **Added: `hekma agent kinds [--json]`** lists the built-in kinds and the nine agents the Adapter Gallery has for the `acp` kind, with the `--command` and `--args` each needs, whether it is on your `PATH` and how far it is tested. `hekma agent register --help` lists them too. It starts no host.
> - **Changed: an unknown `--kind` that names a known agent answers with the command for it**: `--kind opencode` says `hekma agent register <name> --command opencode --args acp`. Registering `claude`, `codex` or `crush` as the command warns that they do not speak the Agent Client Protocol and names the third-party adapter that does.
> - **Added: a warning for a limit that cannot trigger.** A token or dollar limit on an `acp` agent whose model calls do not pass the metering proxy is still written, by `register` and by `config set`, and stderr now says that nothing counts it unless the agent reports its own usage. `docs/adapters/opencode.md` gains the settings that make opencode's budgets count.
> - **Added (Control API): `config` on `POST /v0/instances`**, the first config entries, and `config_warnings` in the answer when it was sent. A host older than this ignores `config`; the CLI then writes the entries one by one and removes the registration if one is refused.
> - **Engine surface:** additive, `Engine::register_with_config`, `RegisterError` and `NATIVE_KINDS`.
> - **Unchanged:** existing exit codes and `--json` documents. The contradictory flag combinations have their own code, `hekma::agent::register_invalid` (exit `2`).

> **Shipped in v0.13.0 — v0.13.0, the terminal release: `hekma-engine` 0.13.0 and `hekma-host` 0.2.0 publish to crates.io; `hekma-adapter-api` and `hekma-adapters-hermes` stay at 0.3.0.**
>
> - **`hekma` 0.13.0** (the CLI the tag publishes) ships every banner below retitled "Shipped in v0.13.0", from "state words are coloured by what they mean" up to "`hekma top` acts".
> - **`hekma-engine` 0.12.0 → 0.13.0** is additive for hosts: the reads behind the live views, listed in the banners below as "Engine surface within `hekma-engine` 0.13.0". Nothing a 0.12.0 host builds, matches or implements changes, and `state.db` keeps its schema.
> - **`hekma-host` 0.1.0 → 0.2.0** serves the Control API additions marked "since 0.13.0" and depends on engine 0.13.0. `GET /v0/version`'s `host_version` and the OTLP `service.version` report 0.2.0.
> - **`hekma-adapter-api` and `hekma-adapters-hermes` stay at 0.3.0**: nothing under their directories changed since v0.12.0, so their publish steps skip.
> - **Human-readable output changes in this minor release; `--json` documents and exit codes do not.** The release notes' "Before you upgrade" lists what a script that reads human text should check.

> **Shipped in v0.13.0 — `hekma top` acts: pause, stop, hold, budget and more, each asking first with the host's plan; `hekma top --host` watches a remote host.**
>
> Announced ahead of the release that shipped it:
>
> - **Added: action keys in `hekma top`**: `p` pause, `r` resume, `h` hold, `u` release, `d` drain, `t` stop, `w` reject, `c` close, `v` reroute (`--via` a route, or back), `b` the budget editor and `e` labels. Every action key is lower case and its capital does nothing, so caps lock never turns a view key into an action. Anything that ends, parks or breaches a Run, and any action on more than one Run, opens a dialog with the host's dry run for each Run (`pauses agent pay-triage: 3 Runs`, `active → held`), the CLI command that does the same, and `[y/N]`: only `y` confirms, `enter` never does. Resume, release and a label edit act at once when the plan reaches only that Run, and leave an undo line. `space` marks Runs and `*` takes every Run the Selector matches, as the host's minted set (more than 1000 is refused, never cut). Actions are bound to Run ids, and the board's order holds while a dialog or a mark is open. On `y` the plan is asked again (a set is minted again and its table compared): a Run that changed, a set whose Runs changed, or a set token about to expire or refused, comes back as a new dialog and nothing is done. Each action runs on its own thread, the footer shows what is in flight, and `q` asks first while anything is, saying that quitting does not cancel what the host was sent (marked Runs go one request at a time, so the ones not yet sent are not acted on). The first action with no host asks `This starts a Service Host on <state dir>. Continue? [y/N]`. A host without `run-dry-run` (before 0.13) is never sent an action.
> - **Added: the budget editor (`b`)** sets the selected Run's own limits (tokens as whole numbers, dollars read by the engine's parser, `-` clears one) and the Breach Action, flags a ceiling at or below what is used, and the confirm says what the Breach Action does at once.
> - **Added: `hekma top --host <https-url> --bearer-secret NAME [--ca-cert FILE]`** watches and acts on a remote Service Host. The token resolves as `hekma serve` resolves secrets (the environment, then `secrets.toml`); HTTPS goes through the same rustls and ring as the rest of hekma, with the web roots and the given CA tried in turn; `http://` only on loopback, and no `user@` part. A host that cannot be read says why (a refused bearer, an untrusted certificate). The log pane says it is not available remotely.
> - **Added: the find box takes the end of a Run id**: an end that no loaded row matches is looked up (the host's `runs-resolve`, or the state directory) and a single match opens.
> - **Changed: `hekma top --read-only` now also turns every action key off and never starts a host**, besides hiding the log pane.
> - **Unchanged:** no `--json` document or exit code changes. `hekma agent … --selector` and `hekma budget set`'s breach warning print byte-identical text; their plan steps are now shared with `top`.

> **Shipped in v0.13.0 — `hekma top`, a live read-only view of the Fleet; `hekma events` notices a silent stream.**
>
> Announced ahead of the release that shipped it:
>
> - **Added: `hekma top [--selector] [--limit] [--read-only] [--mouse]`**, a full-screen terminal view of every open Run, attention first (an Anomaly, then `held`, `silent` and `stale`), with the budget meter, the 60-second burn rate (`≈ 1.2k tok/s, 60 s average`, `—` where there is none), the live events, and tabs for the Fleet, Policies, calls and the Service Host (with how long open event streams keep an auto-started host up). `enter` opens a Run's budget, usage, its own events and its agent's log, read from this machine's disk; `--read-only` hides the log. Below 80 columns Runs print as two-line cards; below 60x12 `top` says the terminal is too small. It never starts a host on its own: with none running it reads the state directory read-only every 2 seconds, and it moves to a host when one starts and back when it stops. With a host it follows `GET /v0/events` (re-reading at most 4 times a second, and in full every 2 seconds, after a lag and after a cursor the host no longer holds) and shows the age of the data when the host stops answering. Its action keys are in the banner above. It needs a terminal on stdin and stdout and refuses under `CI`, exit `2`, naming `hekma ps --json` and `hekma events`. It is exempt from `--json`, `--dry-run` and `--yes`.
> - **Changed: `hekma events` ends when the stream goes silent.** The host's keep-alive is every 15 seconds; a stream that sends nothing for 45 seconds is treated as a host gone without closing the connection, and the command says so on stderr and exits `0`. Before, a half-open connection kept it waiting for ever.
> - **Added (Control API): a `GET` with `X-Hekma-Passive: 1` is not counted as host activity.** `hekma top` marks its 2-second reads so, so only its event stream holds an auto-started host, for at most 8 hours, and the host idles out after that as it should. Any other method counts as before.
> - **Build:** `hekma top` is behind the `hekma` crate's default-on `top` cargo feature, with ratatui as its one new dependency (crossterm through ratatui's own re-export, without the `event-stream` feature). `cargo install hekma --no-default-features` builds the CLI without it. No `--json` document or existing exit code changes.

> **Shipped in v0.13.0 — errors that say why and what next, help in groups, agent logs in columns, verb lines with both states, and `--json` on `agent start`, `register`, `remove` and `send`.**
>
> Announced ahead of the release that shipped it:
>
> - **Changed: an error is one block on stderr**: `✗ error:` and what went wrong, then `why:` when the error knows, `did you mean:` for a registered agent one or two letters from a name that was not found, `fix:` with what to do next, and `code: hekma::agent::not_found · exit 3`. On a terminal the parts wrap under their labels. The 39 codes (38 here, and `hekma top`'s `hekma::top::not_a_terminal`) are now a stable public surface, listed with their exit codes in `docs/output.md`. A `--dry-run` on one Run that would be refused says so once, on stdout, and keeps its exit code. miette's `fancy` feature is dropped (it was never drawn): 15 crates leave the dependency tree and none is added.
> - **Changed: `hekma --help` lists the commands in groups** (Agents, See what happens, Runs, Steer on the wire, Metering proxy, Host and this binary) with a `Start here:` block. `hekma agent send --help` now shows the help (it used to be a usage error); after the name, `--help` is still sent as text. `agent pause`, `drain`, `usage` and `governance-vectors` keep their long explanations in their own `--help`.
> - **Changed: `hekma agent logs` prints three columns**, `<at>  <stream>  <text>`, with the stream as `out`, `err` or `engine` (it was `[agent-out]`, `[agent-err]`, `[engine]`), the timestamp dim and each stream its own colour. The engine line a budget breach wrote is marked `▴` from the recorded transition, never from its words, and a `--follow` that a breach ended names the breach and the command that undoes it. `--json` (NDJSON) is unchanged.
> - **Added: `hekma agent logs --tail N` and `--stream out|err|engine`**, and `hekma agent start --follow` (`-f`), which follows the agent's output after the start.
> - **Changed: `agent start`, `stop`, `pause`, `resume` and `drain` print one line naming the state left and the state now**, `✓ echo1 started   ○ registered → ● running   session · host pid 4812`, with how long a stop or drain waited; on a terminal a waiting line counts the seconds on stderr, and `start` and `pause` add a dim `next:` command. A verb on a Selector prints one summary and one aligned row per Run, and `budget set`'s Run-scoped note is printed once instead of on every row. **The bare state word** (`running`, `stopped`, …) still ends stdout in this release and is removed in the next minor: read `--json` or the exit code instead.
> - **Added: `--json` on `hekma agent start`, `register`, `remove` and `send`**, one document each with `schema_version: 1` and `verb` (documented in `docs/commands.md`). For `send`, flags go before the text; `hekma agent send <name> -- --json` sends `--json` itself.
> - **Scripts:** exit codes and every existing `--json` document are unchanged. A script that greps human text needs a look: error lines, `agent logs` lines, verb lines and set rows read differently.
> - **Engine surface within `hekma-engine` 0.13.0:** additive, `TransitionEvent::engine_line_text`, the text of the `engine` capture line a transition writes.

> **Shipped in v0.13.0 — `hekma status`, `events`, `why` and `doctor`; `hekma calls summary`; `hekma agent usage --since`; and the end of a Run id works wherever a Run id does.**
>
> Announced ahead of the release that shipped it. The new commands' `--json` documents are at `schema_version` 1 and listed in `docs/output.md`; no existing `--json` document or exit code changes.
>
> - **Added: `hekma status [--json]`**, one screen on the state directory: HOST, PROXY, FLEET, RUNS and UPDATE. It never starts a host (it finds one through `control.json` and reads the state read-only), says when a migration is pending instead of running it, and its UPDATE row reads the last update check's cache only, never the network; `HEKMA_NO_UPDATE_CHECK`, `KTESIO_NO_UPDATE_CHECK` and `CI=true` show as turned off. `hekma status` runs no passive update check itself. Exits `0` whatever it finds.
> - **Added: `hekma events [--selector] [--kinds] [--since <seq>] [--json]`**, a live tail of the running host's event stream: one line per event, or NDJSON records `{"schema_version":1,"seq":N,"event":{...}}`, with the host's `lagged`, `filter-error` and `replay-error` markers as records with `"seq": null`. It never starts a host: with none running it exits `1`. A `--since` the outbox no longer holds, or one past its tail, exits `2`; when the host shuts down the command exits `0`.
> - **Added: `hekma why <agent|run-id> [--json]`** prints the engine's explanation of a state: since when, its causes (a latched breach and the limit and Policy behind it, a hold, a pause, a failure, an end) and the commands that would change it. Exit `3` when no agent has the name and no Run id matches.
> - **Added: `hekma doctor [--json]`** checks the state directory, `secrets.toml` and the Shim's host key (owner-only, with a `chmod 600` fix; not checked on Windows), a stale `control.json`, a host from another build, a pending migration, no Policy Rate, the running host's handoff check, and the terminal's colour, UTF-8 and width. It never starts a host; the host-only checks say "not checked here". Exits `1` when a check fails.
> - **Added: `hekma calls summary --by model|run|binding|day [--from --to --run --binding] [--json]`**, the per-call records summed by the engine, with the estimated cost (`—` where no Rate prices the calls); `--json` is the `GET /v0/calls/summary` document.
> - **Added: `hekma agent usage <name> --since <period> [--json]`**, one agent's usage since `30m`, `24h`, `7d`, `2w` or an RFC 3339 time, summed by the engine. Without `--since` the command is unchanged.
> - **Added: the end of a Run id is enough.** Every command that takes a Run id also takes its last 6 to 26 characters (`hekma run show 5P0R2T`). A suffix that ends several Run ids exits `2` and lists them; one that ends none exits `3`. A registered agent's name still wins over a suffix that spells it. Before, a suffix was refused as an unknown Run id or agent.
> - **Engine surface within `hekma-engine` 0.13.0:** additive, `owner_only_file_check_applies()`, whether `check_owner_only_file` really inspects a file's permissions on this platform.

> **Shipped in v0.13.0 — the line-mode look: state marks, budget meters, tables that drop whole columns, one card per `show`, one usage note.**
>
> Announced ahead of the release that shipped it:
>
> - **Added: a mark beside every state word** (`● running`, `‖ paused`, `✗ failed`, `○ registered`, `▴` for an Anomaly), each with a one-column ASCII twin (`*`, `=`, `x`, `o`, `!`). The ASCII set is used under `HEKMA_ASCII=1`, `TERM=dumb`, a locale whose codeset is not UTF-8 (`C`, `POSIX` included), or a Chinese, Japanese or Korean locale, whose terminals draw these marks two columns wide; `HEKMA_ASCII=0` forces Unicode. An unset locale means Unicode.
> - **Added: one 17-column budget meter** in `hekma agent list`, `hekma ps`, `hekma agent show` and `hekma budget show`: ten cells, a tick at the limit, an overflow cell and the percentage, rounded so a full bar always means the limit is reached. It is yellow from 80% and red from 100%, and the words beside it say `2900 left` or `over 400`. A table row draws the tightest limit and `+N` for the others. The engine now answers which limit is tightest: `BudgetView::limit_uses()`, `limit_uses_with()`, `tightest()`, `LimitUse` and `ScopeUsage` are new public API in `hekma-engine` 0.13.0.
> - **Changed: `hekma agent list` and `hekma ps` drop whole columns to fit the terminal** instead of cutting cells, least important first, and a stderr note names what went; `--wide` shows every column (and, on `agent list`, AGENT HOME). Headers are upper case and dim, numbers right-aligned, and there is no rule line. A title line counts the rows (`▸ Fleet  3 agents · 1 running · 2 registered`, `▸ Runs  3 listed · 1 healthy open Run`); the `ps` count line also stays on stderr. `agent list` lists failed agents first. Below 60 columns each row prints as a card. In a pipe the tables still lay out to 80 columns.
> - **Changed: `hekma agent show`, `run show`, `budget show`, `policy show`, `binding show`, `proxy show`, `run keys`, `run retention` and `run sweep` print one label/value card**: a `▸` heading with the state, upper-case dim labels, values aligned and wrapped, never cut, and a limits grid with a meter per limit. `hekma policy create`, `change` and `delete` and `hekma binding create` lead with a `✓` line.
> - **Changed: the 280-character Usage Ledger note is gone from every command.** `hekma agent list` and `hekma agent usage` print one line, `dollars are off: no Rate configured (cost.rate.input / cost.rate.output)`, only when no Rate is set; the full text is in `hekma agent list --help` and the docs. Nothing follows a `--json` document on stderr but the notes that were already there for a reason (the update notice, a dry run's notes).
> - **Scripts are unaffected:** every `--json` document and exit code is byte-identical across `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `TERM`, the locale, `HEKMA_THEME` and `COLUMNS`, and a test now pins that. A script that greps the human tables or cards needs a look: headers and labels are upper case, and `agent show` no longer prints the "Capabilities for" and "Runtime status" headings.

> **Shipped in v0.13.0 — Control API additions for live views: `features[]`, available verbs and dry runs, burn rate, latch times, calls summary, Run lookup by suffix, event kinds, and an open event stream keeps an auto-started host alive (hekma-engine 0.13.0, hekma-host 0.2.0).**
>
> Announced ahead of the release that shipped it. Every addition is on `/v0`, for the Operator bearer only, marked "since 0.13.0" in `docs/control-api.md`; `schema_version` stays `1`, and `GET /v0/runs` (the `hekma ps --json` document) and `GET /v0/runs/{id}` are byte-identical unless a request asks with `?include=`.
>
> - **Added: `GET /v0/version` carries `features`**, the additions this host serves (`include-verbs`, `include-rate`, `include-latched`, `run-dry-run`, `calls-summary`, `runs-resolve`, `events-kinds`, `sse-holds-host`), so a client can tell an older host apart.
> - **Added: `?include=verbs,rate,latched` on `GET /v0/runs` and `GET /v0/runs/{id}`.** `verbs` gives each verb's `{available, code, reason}` from the same planners that answer the verbs' `409`s; `rate` is the burn rate over the trailing 60 s from the usage ledger's timestamps (`null` below 2 records), projected to the tightest token limit; `latched_since` says when each latched breach latched. An unknown word is `400 invalid-include`.
> - **Added: `{"dry_run": true}` on `POST /v0/runs/{id}/pause|resume|stop|drain|hold|release|reject|reroute|close`** answers `{schema_version, dry_run: true, run_id, verb, would, acts_on, from, to, reasons, affected_runs}` and changes nothing; a verb the Run cannot take answers the act's own refusal.
> - **Added: `GET /v0/calls/summary?by=model|run|binding|day&from=&to=&run=&binding=`**: the per-call records summed by group, with the estimated cost in micro-dollars and its estimate label (`400 invalid-by` for another `by`).
> - **Added: `GET /v0/runs/resolve?suffix=`**: the Runs whose id ends in a 6 to 26 character suffix, with `unique` (`400 invalid-suffix` for a bad one).
> - **Added: `GET /v0/events?kinds=`** delivers only the listed event kinds, filtered at the stream (`400 invalid-kinds` for an unknown kind).
> - **Changed: an open `GET /v0/events` stream counts as a request in flight**, so an auto-started host no longer idles out under a live view, for at most 8 hours from when the stream opened. `GET /v0/host` adds `event_streams` (`open`, `hold_cap_secs`, `hold_remaining_secs`).
> - **Engine surface within `hekma-engine` 0.13.0:** additive, `Engine::run_verbs`, `plan_verb`, `run_rates`, `latched_since`, `resolve_run_suffix`, `calls_summary`, `usage_for_period` (one instance's ledger usage between two times) and `explain` (an agent's or Run's state, since when, causes and remedies), each with its blocking twin; `EngineEvent::kind` and `ENGINE_EVENT_KINDS`; and the types in `hekma_engine::domain::insight`.

> **Shipped in v0.13.0 — palette roles, and the site's shades behind `HEKMA_THEME=brand`.**
>
> Announced ahead of the release that shipped it:
>
> - **Added: `HEKMA_THEME=brand`** draws the CLI's colours in the Hekma site's shades (`#39ff88`, `#ffb000`, `#ff4d5e`, `#3ee6ff`): as truecolour when `COLORTERM` is `truecolor` or `24bit`, otherwise as the nearest 256-colour index (84, 214, 203, 81). The default stays the terminal's own 16 colours, so its theme picks the shades. `ansi` or an empty value is the default; any other value is named in one stderr note. The theme never turns colour on or off: the `--color` rules still decide that.
> - **Changed: every colour is one of six roles** (ok, warn, bad, handle, quiet, text; listed in `docs/output.md`), and clap's help and errors use the same palette. Table column headers are now dim instead of bold 256-colour cyan, and the `▸` before a table's title and the `•` before an info line are now dim instead of cyan: colour is kept for state and for what you can type.
> - This change leaves the words as they were (the line-mode look, above, reshapes them): piped output prints the same characters as before, and `--json` and exit codes are untouched under every theme.

> **Shipped in v0.13.0 — `--color auto|always|never`, and colour decided per stream.**
>
> Announced ahead of the release that shipped it:
>
> - **Added: a global `--color auto|always|never` flag.** `always` colours output even in a pipe (`hekma --color always ps | less -R`); `never` turns colour off; both beat every environment variable. It goes before or after the subcommand. In `hekma agent send` and `hekma agent config set`, a text or value that is exactly `--color` or starts with `--color=` is now read as the flag: put `--` before it to pass it as text.
> - **Changed: with `--color auto`, `NO_COLOR` now beats `CLICOLOR_FORCE`**, and an empty `CLICOLOR_FORCE` no longer forces colour. The order is `--color`, `NO_COLOR` (set to any value), `CLICOLOR_FORCE`, `TERM=dumb` and `CLICOLOR=0`, then whether the stream is a colour terminal. `docs/output.md` is the new page for it.
> - **Fixed: errors, warnings and notes on stderr follow stderr's colour, not stdout's.** With stdout piped and stderr on a terminal, an error's `✗` is now red.
> - **Changed: clap's usage errors and `--help` follow the same choice** (`hekma --color never bogus` prints no colour), in the CLI's colours: flags and commands you can type are cyan, placeholders dim, `error:` red and bold, a rejected value yellow and headings bold, no longer underlined. Help now lists `--color` under every command's Options, and the usage line reads `hekma [OPTIONS] [COMMAND]`.
> - `--json` output and exit codes are unchanged: stdout is byte-identical under `--color always` and `--color never`. The command reference's environment table now names `HEKMA_STATE_DIR` and `HEKMA_NO_UPDATE_CHECK`, with the `KTESIO_*` names as legacy.

> **Shipped in v0.13.0 — state words are coloured by what they mean.**
>
> Announced ahead of the release that shipped it:
>
> - **Fixed: state words in `hekma agent list`, `hekma agent show` and `hekma ps`, and the capability levels `hekma agent register` prints, are now coloured.** The colouring only knew words from the retired skills manager, so `running`, `paused`, `held` and `failed` all printed plain. On a colour terminal, in its own 16 colours: `running`, `active` and `guaranteed` are green; `paused`, `held`, `silent`, `stale` and `best-effort` are yellow; `failed` is red; `registered`, `stopped`, `ended` and `unsupported` are dim; `starting` and `stopping` stay plain. A cell takes its first word's colour, so `held (3 calls, oldest 12s)` is yellow as a whole. This change leaves the text as it was (the line-mode look, above, adds a mark beside each state word): piped output prints the same characters as before, and `--json` and exit codes are untouched.

> **Shipped in v0.12.0 — `hekma-host` publishes to crates.io (0.1.0), and `hekma-adapters-hermes` moves to 0.3.0.**
>
> - **`hekma-host` 0.1.0 joins crates.io** beside the libraries. The `hekma` CLI depends on it (for `hekma serve`), so `cargo install hekma` needs it published. Its version is its own line; `GET /v0/host`'s `host_version` and the OTLP `service.version` report it, not the CLI's version.
> - **`hekma-adapters-hermes` 0.3.0** carries no change of its own: its adapter implements `hekma-adapter-api` 0.3's `AgentAdapter` trait, which the published 0.2.0 does not.

> **Shipped in v0.12.0 — Gemini CLI's Login with Google, tried under the `acp` kind (2026-12-12).**
>
> - **Docs: Gemini CLI stays `characterized` for turns.** Signed in with Login with Google, Gemini CLI `0.73.0` still answered ACP `session/new` with `-32000`: it takes its auth method only from `security.auth.selectedType` in its settings and does not read `GOOGLE_GENAI_USE_GCA` there. With `oauth-personal` selected in the Agent Home it did not answer `initialize` within Hekma's 10 s handshake bound; outside Hekma the same setting met Google's refusal ("no longer supported for Gemini Code Assist for individuals", no Cloud project set). The gallery page now documents the API-key path (`agent.GEMINI_API_KEY`, delivered as the environment variable `GEMINI_API_KEY`) and what happened with Login with Google.

> **Shipped in v0.12.0 — GitHub Copilot CLI and Claude Code (through a third-party adapter) run-verified under the `acp` kind; Gemini CLI's launch and handshake checked.**
>
> - **Docs: GitHub Copilot CLI is run-verified** at `1.0.126-2` (2026-12-12; also at `1.0.84-4` earlier that day, before the CLI updated itself in the background) with `acp.command = copilot`, `acp.args = --acp` (the spelling its `--help` lists; the gallery said `--acp --stdio`, which `1.0.126-2` also takes): register, start, a full prompt turn with the reply retained, pause, resume and a clean stop. It writes no `KTESIO_USAGE` lines, and Hekma takes only its context-grain `usage_update`, so the token and cost cells stay `—`.
> - **Docs: Claude Code is run-verified through a third-party adapter,** `@agentclientprotocol/claude-agent-acp` `0.117.1` (`acp.command = claude-agent-acp`), which runs the Claude Code it bundles (`2.1.341`) with the machine's Claude Code sign-in. The same journey ran. The adapter is not Anthropic's or Hekma's; using it is the operator's supply-chain choice, and every prompt is billed to that sign-in. Its `usage_update` carries an agent-reported cost, which the Service Host surfaces as context usage and never counts as billing-grade usage. The retained `agent.log` keeps the adapter's auth-status notifications, which carry the signed-in account's email address. An engine-observed start was attempted and refused at start: it needs a provider key for Hekma to hold, and a subscription sign-in has none.
> - **Docs: Gemini CLI `0.73.0`** launched and answered the handshake's `initialize`; with no Gemini sign-in on the machine, `session/new` answered `-32000`, so no prompt turn is verified and its turn and metering rows stay `characterized`. The gallery now documents `--acp` (0.73.0 marks `--experimental-acp` deprecated).
> - **Tests:** skip-unless-present smokes for `copilot` and `claude-agent-acp` (register, start, stop; they send no prompt, since both agents bill the signed-in account), and opt-in turn-completion smokes for both (`HEKMA_TEST_REAL_AGENT_TURNS=1`). The Gemini smoke now tries `--acp` before `--experimental-acp`. CI still never launches a real agent.
> - **Docs: every `--kind acp` gallery page and the commands reference showed `config set` before `register`.** `config set` on a name that is not registered is refused (exit 3), so the snippets now register first.
> - **Docs: a known defect is written down.** `hekma agent show` and `list` read with their own engine, so for an agent the Service Host supervises they say no context usage was reported even after the agent reported one; the Service Host's `GET /v0/instances/{name}` carries the figure.

> **Shipped in v0.12.0 — a set `resume` or `release` lifts a child whose holder the same set lifts (hekma-engine 0.12.0).**
>
> - **Fixed: a Selector's `resume` or `release` (and the Control API's `POST /v0/runs/resume` and `POST /v0/runs/release`) refused a child held only by a Run above it, even when the same set lifted that Run.** `hekma agent resume --selector …` over a held Run and the child it holds answered the child `refused` ("it is held because its parent Run … is held", exit 4), and `hekma run show` then read the child `active`. A `release` that listed the child first said the same; one that listed the parent first answered the child `unchanged`. Now, when the same set lifts every Run above the child that holds it, the child acts after the other Runs of the set, is planned again at its turn and answers `resumed` or `released` like the others, in either set order, and the command exits 0. That includes a Run with no wire path held by a paused agent that the set resumes. A child with a holder outside the set, or whose holder's act did not free it (a `release` does not resume a paused agent; a `resume` does not delete the hold on an agent's Run), is still refused (`held by parent`, exit 4), naming the Run that still holds it after the set (not one the set lifts), on the dry run and the act. `--dry-run` plans such a child as acting when the act would.
> - **Engine surface within `hekma-engine` 0.12.0:** additive, `Engine::plan_run_verb_in_set` and `Engine::plan_disposition_in_set` (and their blocking twins).

> **Shipped in v0.12.0 — a resume says an Operator `hold` on the agent's Run still parks its calls (hekma-engine 0.12.0).**
>
> - **Fixed: `hekma agent resume` (by name, by the agent's own Run id or in a Selector set, and the Control API's `POST /v0/instances/{name}/resume`, `POST /v0/runs/{id}/resume` and `POST /v0/runs/resume`) answered `resumed` with no `still_parked` while an Operator `hold` on the agent's own Run still parked its calls.** Only a `release` deletes a hold, so the agent's calls through the metering proxy stayed parked. The answer now says so, names the Run and gives `hekma release <run-id>`, beside the budget `pause` sentence when that stands too. Where only the agent's own Run Key reaches the proxy it says the calls the agent makes with that key stay parked; where the agent reaches the proxy by a metered route, that its calls do. With no hold standing, the answer is unchanged.
> - **Fixed: the same answer no longer says the calls are parked when a reject, or a breach latched under `block`, refuses them.** Those win over a hold and a budget `pause`: the calls get an error, not a wait, and a `release` changes nothing. The resume now says nothing of them, for the budget `pause` sentence as well.
> - **Fixed: a refused resume of a running agent (exit `4`, HTTP `409`) said nothing of an Operator `hold` on its Run.** Where the budget could not pause the agent, the refusal named the ceiling but not the hold, so raising the ceiling left every call parked unnoticed. The refusal (and the `409`'s `error.still_parked`) now adds the hold and `hekma release <run-id>`, beside the budget sentence or alone when only the hold parks the calls.
> - **Engine surface within `hekma-engine` 0.12.0:** none new; `Engine::parked_after_resume` and `Engine::parked_when_resume_refused` word the hold too.

> **Shipped in v0.12.0 — what `reroute --off` and `release` say is true.**
>
> - **Fixed: `hekma reroute <run> --off` said "was already rerouted; nothing changed" on a Run with no reroute, and "rerouted" when it cleared one.** It now says `✓ Run <id> cleared its own reroute`, or `Run <id> had no reroute of its own; nothing changed`, and a `--dry-run` says `Run <id> would clear its own reroute, if one is stored`. A set prints the same lines. `--off` clears only the Run's own reroute, and a Run above can still steer its calls (the proxy uses the nearest reroute up the chain): the answer then names that Run and `hekma reroute <that Run> --off`, in its `qualifier`: a `reroute` off on any Run, a wire-path Run included, now carries one when a Run above is still set to send its calls to a route (a hold or reject above can still win over it; additive in `--json` and the Control API). The `--json` outcome tokens (`rerouted`, `unchanged`, `would-reroute`) are unchanged.
> - **Fixed: on a Run whose own Run Key was revoked, `release` and `reroute --off` said calls made later with a new Run Key "are not held" even while a hold still stood.** A hold on the Run (a `reroute --off` leaves it) or on a Run above it (a `release` leaves it) parks every call of the Run, a relaunched agent's included, and so does the pause of the agent that hosts it. The answer now names each hold or pause that stands, with what lifts it (`hekma release <run>` for a hold, `hekma agent resume <agent>` for a pause). With none standing it says no Operator hold or agent pause parks those calls, and leaves a budget `pause` to the answer's `still_parked`. `--dry-run` words what will stand after the verb, and a set `release` or `reroute --off` words each Run's answer once every Run of the set has acted (a set's `--dry-run` still words each Run from the state before the set acts).
> - **Engine surface within `hekma-engine` 0.12.0:** additive, `Engine::disposition_qualifier` (and its blocking twin), which words a disposition verb's `qualifier` on a Run from the state now.
> - **Docs: the rustdoc of the wire dispositions** now says the Lease an `observed` Run holds does not count for reaching the proxy, being only a heartbeat.

> **Shipped in v0.12.0 — doc corrections: what the lifecycle verbs' refusal names, and which Runs they act on.**
>
> - **Docs: the refusal of `hekma agent pause`, `resume`, `stop` and `drain` on a Run with no wire path names `hekma run close <run-id>` for all four verbs.** The commands and runs pages, and this changelog's entry below, said only `stop` and `drain` name it; only the clause that a reject does not end the Run is theirs. (A `resume` refused because a Run above holds the Run names that Run instead, as before.)
> - **Docs: the refusal that names `hekma hold`, `release` or `reject` is given to a Run with no wire path whose calls, or those of a Run beneath it, reach the metering proxy through a Run Key.** The Control API page (the lifecycle route and `verb-unavailable` rows), the commands reference's run-id row, the runs page's verb table note, and the heading of the entry below and of its release-notes line, gave it only for a Run reached through its own Run Key, though a keyless Run with a keyed Run beneath it gets it too.
> - **Docs: the lifecycle verbs act on the calls of a Run with a wire path and no process, not of any Run that owns no process.** The metering proxy page's "Seeing it", and the release notes' hold, release, reroute and reject, `stopped`/`drained` and Selector-row entries (and the matching `stopped`/`drained` and Selector-row entries here), and the commands reference's Selector rows, said any Run with no process. A child Run has a wire path only when its parent has one, so a child of a self-reported agent has none; the commands and runs pages now say so where they gave "a child Run" as an example.
> - **The Selectors entry, here and in the release notes.** The release notes said a child Run's lifecycle verbs on its calls were not available yet, and this changelog said a child whose calls pass through the metering proxy has them held, released or rejected there. Both now say that is a child with a wire path; a child with none, such as a keyed child of a self-reported agent, is refused naming why.

> **Shipped in v0.12.0 — `hekma agent pause|resume|stop|drain` on a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key says what acts on them.**
>
> - **Fixed: `hekma agent pause`, `resume`, `stop` or `drain` given the id of a Run with no wire path whose calls reach the metering proxy through its Run Key said "none of its model calls pass through Hekma's metering proxy, so there is nothing to hold or refuse".** That is false: `hekma hold`, `release` and `reject` act on those calls. The verbs are still refused for such a Run (exit 4, as before), but the refusal now says they act on a Run's calls only for a Run with a wire path, and names the command that does: `hekma hold <run-id>` for `pause`, `hekma release <run-id>` for `resume`, `hekma reject <run-id>` for `stop` and `drain` (for those two it adds that a reject does not end the Run), and for all four `hekma run close <run-id>`, which ends it. `--dry-run`, `--json`, a Selector and `POST /v0/runs/{id}/pause|resume|stop|drain` say the same. An `observed` Run known only from its telemetry, a Run whose Run Key was revoked and a Run opened without a key, with no Run beneath it that reaches the proxy, keep the "nothing to hold or refuse" reason; a keyless Run with a keyed Run beneath it is pointed to `hekma hold`, and a Run held by `hekma hold` that nothing above holds is told to `hekma release` it, also after its key was revoked (it was told its parent holds it).
> - **Docs: the commands, runs and Control API pages said the lifecycle verbs act on the calls of any Run whose calls pass through the metering proxy.** They now say that is a Run with a wire path, and that a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key takes `hekma hold`, `release` and `reject`.

> **Shipped in v0.12.0 — a set `resume` or `release` says what still parks a Run after the whole set has acted (hekma-engine 0.12.0).**
>
> - **Fixed: a Selector's `resume` or `release` (and the Control API's `POST /v0/runs/resume` and `POST /v0/runs/release`) could tell a Run its calls stay parked for a reason the same set then lifted.** Over a held Run and its held child, the child could answer "a Run above it is held" although the set resumed the parent and `hekma run show` read the child `active`; a `release` that listed a child before its parent said the same, and a Run inside an agent could be told "its agent is paused" while the set resumed the agent's own Run. Each Run's `still_parked` is now written from what stands once the whole set has acted. A Run acted on through its calls that stays parked still says why, and a refused Run keeps its refusal. An agent's own Run, resumed as the agent, is worded as a single Run's answer is: from the agent's budget `pause` and from any Operator `hold` on its Run. A single Run's answer is unchanged.
> - **Engine surface within `hekma-engine` 0.12.0:** additive, `Engine::parked_now` (and its blocking twin), which words what parks a Run's calls from the current state.

> **Shipped in v0.12.0 — doc corrections: an `observed` Run's Lease, and the Selectors entry.**
>
> - **Docs: the refusal of `hold`, `reject` and `reroute --via` on an `observed` Run.** The commands reference and the Control API page listed an `observed` Run among Runs with no wire path, no Lease and no active Run Key. It holds a Lease, a heartbeat that no call goes through; the pages, and the runs page, now say that Lease does not count.
> - **This changelog: the Selectors entry said a child Run's lifecycle verbs act on calls Hekma "cannot hold or reject yet".** A child whose calls pass through the metering proxy has them held, released or rejected there, as the hold, release, reroute and reject entry says; the Selectors entry now says so.

> **Shipped in v0.12.0 — what `release` and `reroute --off` say when nothing reaches the proxy.**
>
> - **Fixed: on an `observed` Run, `release` and `reroute --off` said it reaches the metering proxy by "no wire path, Lease or active Run Key now".** It holds a Lease (its telemetry's, or its announce's), which no call goes through; the answer now says that Lease is only a heartbeat.
> - **Fixed: a Run that never held a Run Key was told a call still parked there "was made with a Run Key since revoked".** An `observed` Run known only from its telemetry, or a Run opened without a key, is now told no call of its own is parked there, and that a call a Run beneath it made with a key since revoked is refused once released. A Run whose own key was revoked is answered as before.

> **Shipped in v0.12.0 — two refusal messages of `hold`, `reject` and `reroute` corrected.**
>
> - **An `observed` Run's refusal said it holds no Lease.** It holds one, a heartbeat that no call goes through (its telemetry's, or its announce's); the message now says so.
> - **On an agent's own Run without a Run Key, `reject` and `reroute` were told to "hold it once" the agent has a key.** The way out now names the verb typed, and a `reject` offers stopping the agent instead, which ends the Run.

> **Shipped in v0.12.0 — a refused hold under `--json` prints the results document.**
>
> - **Fixed: a `hekma hold|release|reject|reroute <run-id> --json` the Service Host refused printed only the error on stderr,** so a script reading the document got nothing. It now prints it, with one `refused` row carrying the code and message, as a refused `hekma agent resume --json` does. The exit code is unchanged.

> **Shipped in v0.12.0 — a hold-family set answers `held`, `released`, `rejected` and `rerouted`.**
>
> - **A Selector's `hold`, `release`, `reject` or `reroute`, and the Control API's set routes, used the bare verb as each row's `outcome`** (`Run <id> hold`), unlike one Run's answer and every other set. They now answer in the past tense.

> **Shipped in v0.12.0 — doc corrections: a raised ceiling does not resume a paused agent, and what a refused hold says.**
>
> - **Raising or clearing the ceiling does not resume an agent a budget `pause` paused:** it drops the breach, and the agent stays paused with its calls parked until `hekma agent resume`. The hosting, metering-proxy and announce pages read as if the ceiling freed the calls.
> - **`observed` Runs:** `release` and `reroute --off` succeed there; the runs page said every acting verb fails fast. A refused `hold`, `reject` or `reroute` says why nothing reaches the proxy rather than naming a depth.
> - **A stop that fails** is named where the Control API and the commands page said a normal host stop stops a detached agent.

> **Shipped in v0.12.0 — `stop` and `drain` of a Run with a wire path and no process end it `stopped` or `drained` (hekma-engine 0.12.0).**
>
> - **The end cause now names the Operator's verb.** `hekma agent stop` and `drain` on a Run that owns no process and has a wire path (by run id, through a Selector, or over the Control API) rejected its calls and ended it with cause `closed`, the same as a client closing its own Run. It now records `stopped` or `drained`; `hekma run close` and the close routes still record `closed`, and a Run beneath that the stop ends reads `parent-ended`. Runs are in no release yet.
> - **The reject and the end are one write.** A `stop` or `drain` can no longer leave the Run open with its calls refused, or answer `stopped` for a Run that something else had just ended.
> - **Engine surface within `hekma-engine` 0.12.0:** additive, `Engine::end_run_for_verb` (and its blocking twin), which rejects and ends in one write, and `RunLifecycleVerb::end_cause`.

> **Shipped in v0.12.0 — a quiet Run with no Lease is marked `silent` with cause `idle` (hekma-engine 0.12.0).**
>
> - **Fixed: the sweep recorded `lease-expired` for every Run it marked `silent`,** including a binding's Run, a hint child or an opened child (swept only under the `wire-and-children` scope) that never held a Lease. The `status-changed` event's cause is now `idle` for a Run that holds no Lease, and stays `lease-expired` for a Run whose Lease lapsed. The windows, the statuses and the later causes (`silent-window`, `kept-by-child`) are unchanged. Runs are in no release yet, so no released consumer reads the old value.

> **Shipped in v0.12.0 — a Selector verb over Runs with a wire path and no process says it acted on their model calls (hekma-engine 0.12.0).**
>
> - **Fixed: `hekma agent stop|pause|resume|drain --selector` printed `(agent ?: ?)` for a Run with a wire path and no process.** The row now says what was acted on, `Run <id> stopped (its model calls; the process keeps running)`, naming the agent for a Run inside one. A `resume` row says `(its model calls)`. For a Run inside an agent the process clause is said only while that agent is `running`, in the rows and in the note on a single run id, which claimed it even for a paused agent. `--dry-run` rows say the verb would act on the model calls.
> - **`--json` and the Control API carry `acts_on: "calls"`** on those rows, with `agent` for a Run inside an agent. `acts_on` is new on the Control API answers and the set rows (a single run id's `--json` already carried it), and `agent` is new on both; the fields are additive.
> - **An agent that could not be read back after its verb is named,** with `hekma run show` as the way to check it, and its result carries `agent`.

> **Shipped in v0.12.0 — doc corrections: the open-Run caps and when a kept Run returns to `active`.**
>
> - **A Run's subtree cap counts every open Run in it,** including Runs the Operator or a Host opened; only a Caller (an open, an announce or a parent hint, an agent's own included) is refused or kept on the parent. The pages and the `too-many-children` message said "Runs that Callers created".
> - **A kept `silent` Run does not always return at the next sweep tick:** one pass returns at most 500, and one whose own calls are held or parked stays `silent`.

> **Shipped in v0.12.0 — hold, release, reject and reroute work on any Run whose calls reach the proxy (hekma-engine 0.12.0).**
>
> - **Fixed: `hekma hold` and `hekma release` were refused on a self-reported agent's own Run and on the Runs inside it.** They were refused for any Run with no wire path, even though the Run's Run Key reaches the metering proxy and a pause above it already parked its calls. `hold`, `reject` and `reroute --via` now act on a Run with a wire path, a Lease or an active Run Key, or with such a Run beneath it (a grouping Run opened without a key can be held for the keyed Runs under it), so a call made with such a Run's key is parked by a hold and let through by a release. For a Run with no wire path they act only on the calls made through the proxy with its Run Key: a self-reported agent may send its calls straight to its provider, and every answer says that those are not held (`qualifier` in the Control API). A Run that reaches the proxy by none of those, such as an `observed` Run known only from its telemetry, and an ended Run are refused (exit 4), with the reason named; `--dry-run` shows the same refusal, and a reroute to a route that does not exist.
> - **`release` and `reroute --off` never depend on a key.** They only clear what is stored, so a missing key never refuses them, and a hold whose Run Key was revoked (`hekma run revoke-keys`, an exposed key, a crashed agent) can still be released. The answer says nothing reaches the proxy now.
> - **`hekma release` on a Run inside a paused self-reported agent** is refused, naming the paused agent and `hekma agent resume`, and on the agent's own Run it says the calls it makes through the proxy with its Run Key stay parked.
> - **Engine surface within `hekma-engine` 0.12.0:** breaking, `DispositionOutcome` gains a `qualifier` field (a host that builds one must set it); additive, `Engine::plan_disposition` (the read-only plan of a hold, release, reject or reroute).

> **Shipped in v0.12.0 — `hekma budget set --dry-run` shows what a Run with no agent would breach (hekma-engine 0.12.0).**
>
> - **Fixed: the dry run left out the breach for a Run with no agent.** A lowering that would breach a binding's, announced or wire Run at once printed only "would be lowered", and the real write then paused or blocked it. Only a Service Host serves the metering proxy that decides this. The dry run now asks a Service Host that is already running for its plan and lists what would fire (`would breach: tokens per-run at 300 (ceiling 100, pause)`, and `fired` in `--json`, over one Run or a Selector). It starts no host to plan (the first command after an upgrade may start one to migrate the state database, as every read-only command does) and still writes nothing.
> - **With no Service Host running, the dry run says what it leaves out.** It plans from the state directory alone and prints one note on stderr: a Run with no agent is planned without the metering proxy, so a breach it would fire is not shown. The same note names the reason when a host is running but could not give a plan (it is then not asked again for the rest of the command, so a Selector does not wait on it Run by Run). The note appears whenever a Run with no agent was planned without a host, even for a change that could not breach it; a Run with an agent is planned the same with or without a host. `--json` output has the same shape.

> **Shipped in v0.12.0 — doc corrections: a budget pause that could not pause an agent, and a stop that failed.**
>
> - **An agent's budget `pause` lifts when an Operator resumes the agent it paused; where the budget could not pause the agent, when the ceiling is raised or cleared.** Raising the ceiling of an agent the budget did pause leaves it paused, its calls parked until `hekma agent resume`. The hosting, metering-proxy and announce pages said "until a resume lifts it", which is not true of a `pause` that could not pause the agent: a resume of a still-running agent is refused.
> - **A normal host stop stops every agent through the bounded ladder, but a stop that fails leaves the agent.** The host prints `NOT stopped … it may still be running` and still exits `0`; a detached agent can then outlive the host, and the next host adopts it as after a crash. The hosting page said a normal stop left no agent running.

> **Shipped in v0.12.0 — ending a Run ends every Run beneath it (hekma-engine 0.12.0).**
>
> - **Fixed: closing a parent Run left its child Runs open, with their keys still valid.** A child ended with its parent only inside a supervised agent. Close a "review PR 42" Run and the "tests" and "lint" Runs opened under it stayed open, and under the default sweep scope nothing ever ended them. Now any end (`run close`, `stop` or `drain`, a removed binding, the sweep's silent window, an agent's stop) ends every Run beneath it, whether opened, named by an `x-hekma-run` hint or announced, and revokes their Run Keys and refresh credentials (cause `parent-ended`; `parent-stopped` under a stopped agent). Calls the proxy was holding for them are refused.
> - **This changes what a held Run's end does.** Ending a held Run, or closing a Run inside a paused agent, used to free the Runs beneath it or leave them held. It now ends them.
> - **The sweep keeps a Run with work beneath it.** So that a quiet parent does not take a busy child with it, a Run is not swept while any Run beneath it had a call or heartbeat within the idle window, holds a live Lease, or is held or paused. A `silent` one returns to `active` (cause `kept-by-child`) unless its own calls are parked, and shows no end time.
> - **A Selector `stop` or `drain`** that matches a Run and one beneath it reports both as done, whichever was acted on first.
> - **Parent-hint Runs share the per-root cap.** A Run's whole subtree is full at 1,000 open Runs, however they were opened. Past it a hint (an agent's own included) or an `x-hekma-announce` header keeps the call on the parent, and a Caller's open or endpoint announce is refused. The Operator and a Host are never refused, but their Runs count. This bounds how much one end has to do.

> **Shipped in v0.12.0 — a refused resume says what parks the agent's calls (hekma-engine 0.12.0).**
>
> - **A resume of a running agent whose budget `pause` still parks its calls says so.** An agent the budget could not pause (the adapter does not support pause, or the pause failed) stays `running`, and resuming a running agent is refused (exit `4`, HTTP `409`) with no word about its parked calls. The refusal now says its calls are parked by the budget and what lifts them, by name, run id or Selector: raising or clearing the ceiling with `hekma budget set`, or, for a `pause` still pending, pausing the agent and then resuming it; where the budget could not pause the agent, only the ceiling does and `hekma agent resume` cannot. The Control API's `409` carries the sentence as `error.still_parked` and at the end of `error.message`. A refusal where no budget `pause` parks the agent's calls is unchanged.
> - **Fixed: the docs said every `resume` of such an agent says its calls stay parked.** Only a resume that goes through does; one of a running agent is refused, as above.
> - **Engine surface (additive within 0.12.0):** `Engine::parked_when_resume_refused` (and its blocking twin) returns the sentence for a refused resume of a running agent.

> **Shipped in v0.12.0 — pausing an agent parks its calls at the metering proxy (hekma-engine 0.12.0).**
>
> - **Fixed: a paused agent could keep spending.** Pausing an agent stopped its process and marked its Runs `held`, but the metering proxy still forwarded their calls, and the provider billed them. On Windows the pause is best-effort and the process keeps running, so the paused agent itself went on calling the model. On every system, a helper the agent started outside its paused process group, or another tool given one of its Run Keys, could too. The proxy now parks every call made for a paused agent's Runs, the same as under `hekma hold`, until the agent resumes, then releases them in the order they arrived. That covers the agent's own Run and every Run inside it, whether the pause came from `hekma agent pause`, a budget's `pause`, or the adapter's own pause command. The hold's rules apply: at most 32 parked calls per Run (then a retryable `503 hekma_hold_full`), `GET`, `HEAD` and `OPTIONS` pass, and `hekma ps` and the call records show the parked calls as held calls. Stopping a paused agent refuses its parked calls with `401 hekma_credential_revoked`; none is forwarded. A call already sent when the pause lands completes and is billed.
> - **Fixed: a budget `pause` on an agent that cannot be paused kept spending.** When the adapter does not support pause, or the pause failed, the breach was recorded and the agent went on calling the model. Its calls are now parked until you raise or clear the ceiling, and a `resume` that goes through says so. Where the budget did pause the agent, your resume means "go ahead and spend", as before: its calls flow and the breach does not fire again.
> - **One-way upgrade: `state.db` migrates to schema 32,** which records on each latched budget `pause` whether it could pause the agent and whether you resumed it. An older Hekma cannot open the state afterwards. A `pause` latched before the upgrade on an agent that is not paused (you resumed it, or it could not be paused) is recorded as resumed, so it parks nothing, as before the upgrade; one on a paused agent holds its calls until you resume it.
> - **A drain lets the work in hand finish**, model calls included; and a resume that runs the adapter's own resume command stops parking just before it, since the command may need a model call (calls are parked again if it fails).
> - **`hekma release` says when calls stay parked**, and what lifts them, instead of reporting a release (or "already released") over a paused agent's calls.

> **Shipped in v0.12.0 — `serde_json` upgraded to 1.0.157 (hekma-engine 0.12.0).** Two advisories were published against 1.0.154: RUSTSEC-2026-0649 (deserializing a `RawValue` from a map skips JSON validation) and RUSTSEC-2026-0650 (parsing a `Value` from untrusted input can overflow the stack). The lockfile now pins the patched version.

> **Shipped in v0.12.0 — an agent's pause holds every Run it started (hekma-engine 0.12.0).**
>
> - **Fixed: an agent's pause now holds every Run the agent started.** A release of one is refused, naming the paused agent and `hekma agent resume`, until the agent resumes; `resume` on such a Run names the paused agent too. (Closing a Run ends the Runs beneath it: see "ending a Run ends every Run beneath it" above.)

> **Shipped in v0.12.0 — doc corrections (hekma-engine 0.12.0).**
>
> - **Fixed: `hekma run retention` hid the Runs a cut-short first pass compacted.** A pass stopped by a shutdown counts its Runs but never records its end, so the text said `no pass yet` though Runs were already compacted. It now says no pass has finished yet and shows the count. `--json` and `GET /v0/retention` always carried it.
> - **Holds and pauses.** A hold leaves alone a Run beneath it that can never reach the metering proxy; an agent's pause holds it anyway. A hold reaches the open Runs beneath. Stopping a paused agent ends the Runs inside it.
> - **Detached agents.** A detached agent survives a crash or a kill of its host. A normal host stop stops it, unless it runs in its own Shim with Handoff Mode on. An in-place upgrade stops it unless it runs in its own Shim. The docs, code comments and the adopted-paused notice now say so, and say what happens to a paused detached agent in each case.
> - **Supervision after the command exits.** The troubleshooting, getting-started and CI pages said an agent is supervised only while the command that started it runs. The local Service Host supervises it after that command exits.

> **Shipped in v0.12.0 — the CLI asks before a limit change that bites at once (hekma-engine 0.12.0).**
>
> - **`hekma budget set` and `hekma policy create|change|delete` show a change that breaches at once before making it.** Lowering a ceiling to or below a Run's usage breaches it in the same write, so the Breach Action applies to the Run's next call straight away; an operator lowering a running agent's cap below its spend got no warning that its next call would be refused. The CLI now plans the change first. When anything would fire, it prints on stderr each Run (with its agent), the limit, the usage against the new ceiling, and what the Breach Action does to the next call (`warn` serves it with a warning, `pause` parks it, `stop` stops the Run, `block` refuses it with HTTP 402), then asks `Continue? [y/N]` on a terminal. Only `y` or `yes` goes ahead; any other answer prints "Nothing was changed." and exits 0. When the plan cannot be read, the CLI says so and asks just the same. `--yes` skips the question (`hekma policy create`, `change` and `delete` gain the flag) and the warning still goes to stderr. With no terminal (stdin or stderr not a terminal) the warning goes to stderr and the change goes ahead, so existing scripts keep working. Over a Selector, `budget set` plans the exact set the host selected. A change that fires nothing (a raise above the usage, a lowering that stays above it, most clears) never asks, and neither does `--dry-run`; a clear that hands a limit to a lower ceiling, or a new Breach Action on a ceiling already at the usage, can fire and is shown like a lowering. A Policy delete can breach too (its Runs fall to a lower ceiling) and is asked the same way. `hekma policy create|change|delete --dry-run` now also lists each Run the write would breach at once (`breaches` in `--json`, dry runs only), and a declined `--json` write prints its document with `"declined": true` (`hekma budget set` and every set-taking verb whose Selector question is answered no included; the field is absent otherwise). The Control API is unchanged.
> - **Engine surface (additive within 0.12.0):** `Engine::plan_policy_breaches` and `Engine::plan_policy_delete_breaches` (and their blocking twins) plan which open Runs a Policy create, change or delete would breach at once, as `PolicyBreachAtOnce` entries, reading only. Like the write, it covers Runs with no agent of their own (`instance` is `None` for them) and prices a child Run's dollar ceiling with its agent's Rate. Before a `budget set` write, the CLI plans through the local Service Host's own dry run, so a Run with no agent is planned as the host acts on it.

> **Shipped in v0.12.0 — budget changes act at once on a Run with no agent (hekma-engine 0.12.0).**
>
> - **Fixed: a breach latched under `pause` or `block` on a Run with no agent of its own (a binding's Run, an announced or wire Run) was never lifted.** Raising its ceiling (`hekma budget set`), clearing the ceiling (`--clear`), or a Policy change that raised or removed it, all left the latch in place, so new calls stayed parked under `pause` until they timed out, or were refused `402` under `block`. The Run stayed stuck until it ended. A raise or a clear now lifts the latch, as it always did for a Run with an agent; the next call is served.
> - **Fixed: a ceiling lowered to or below such a Run's usage fired only after its next call.** That call was forwarded and billed before the Run was paused or blocked. The lowering now breaches at once, as it does for a Run with an agent, and its dry run lists that breach (`hekma budget set --dry-run` does when a Service Host is running, and says on stderr that it cannot when none is).

> **Shipped in v0.12.0 — a compacted Run keeps whether it was priced (hekma-engine 0.12.0).**
>
> - **Fixed: a compacted unpriced Run no longer shows a made-up `$0.00`.** A Run with no cost and no Rate shows `—` for its dollars while live. Once compacted, `hekma run show` printed `$0.00 (estimated)` for it, and its JSON and the Control API's `410` `compacted_run` body said `cost_micros: 0`. Compaction now records whether the Run was priced, by the same rule the live view uses (a cost above zero, or a Rate resolved for the Run). An unpriced summary shows `—` and its `cost_micros` is `null`; a priced Run with no cost keeps a true `$0.00`. A Run whose stored Policy resolution cannot be read is still compacted: a cost prices it, and a zero says its pricing is not known; the pass names such Runs in a diagnostic. The live Run document is unchanged: its `usage.cost_micros` is still `0` for an unpriced Run.
> - **One-way upgrade: `state.db` migrates to schema 31,** which adds the priced flag to compacted summaries. A summary compacted before it with a cost is marked priced. One with no cost cannot be told apart, so it keeps its cost, `hekma run show` adds a line saying it may be an unpriced Run, and its JSON carries `pricing_known: false`.
> - **Engine surface (breaking within 0.12.0):** `CompactedRun.cost_micros` is now `Option<i64>` (`None` when unpriced), and `CompactedRun` gains `pricing_known: bool`. `RunView::priced()` is new: the rule both the live view and compaction use.

> **Shipped in v0.12.0 — an in-place upgrade keeps the agents the old host adopted (hekma-engine 0.12.0).**
>
> - **Fixed: `hekma serve --upgrade` dropped an agent the old host had adopted** (after a crash or a restart) rather than started. The old host's release cleared the agent's owner but not its adoption lease, so the new host, which opens while the old one is still alive, skipped it as held by another live engine. The agent kept running in its Shim with no host watching it, and the next upgrade or stop ended it. The release now clears both, and the new host reconnects to it.
> - **Fixed: the new host's notice counted agents it did not hold.** `took over from the previous host in place; N agent(s) reconnected` counted the Fleet's running rows. It now counts only the agents the new host holds (the same count goes to the old host for its `handed over to the successor` note), names them (`: a, b (detached)`), and names any agent it did not reconnect to as `NOT reconnected`. A Shim still closing the old host's connection gets a moment (2 seconds) before the new host gives up on it.
> - **Engine surface within 0.12.0:** `HostRecovery` gains `skipped`, the agents the open found running but did not reconnect to (breaking for code that builds a `HostRecovery` literal); `StateStore` gains the defaulted `release_spawn_hold`.

> **Shipped in v0.12.0 — the schema-20 upgrade no longer silences busy Runs (hekma-engine 0.12.0).**
>
> - **Fixed: the first sweep after the schema-20 upgrade no longer marks busy Runs `silent`.** The upgrade set each open Run's last activity to its `updated_at`, which older builds never moved on a proxied call. Within seconds of the first start, the sweep marked every active wire Run (one with no process and no Lease) not updated in 15 minutes `silent` with the `going-silent` Anomaly, busy ones included, and ended those with no call in the next 60 minutes. The upgrade now sets last activity to its own time, so every open Run's idle window starts at the upgrade. No released build had this: v0.11.0 and earlier have no schema 20. A state directory a build from `main` already moved past schema 20 keeps the seed it got.

> **Shipped in v0.12.0 — retention and compaction corrections (hekma-engine 0.12.0).**
>
> - **Fixed: stopping the retention task left a pass already running.** Each pass runs as its own task, and stopping the task cancelled only the loop around it, so a pass in progress at shutdown went on queueing writes while the shutdown drained. Stopping the task now cancels the pass too (a write it already queued still completes), and each batch of compacted Runs is counted in its own transaction, so `hekma run retention` still counts a pass cut short. The per-call files such a pass deleted may go uncounted.
> - **`GET /v0/runs/{id}` on a compacted Run answers `410 Gone`, code `run-compacted`,** with the summary `hekma run show --json` prints in the error body under `compacted_run` (a `200` is still always a `run` document), instead of `404 run-not-found`. A Run never stored is still a `404`; a store failure reading the summary is a `500`, not a `404` (the CLI says so too); every other route on a compacted Run's id is still a `404`, except the reconciliation routes (a new submission is `409 run-compacted`; the stored ones still list).
> - **The retention pass runs wherever the engine runs.** It ran only inside the metering proxy's sweeper, so an engine with the proxy off (or one that failed to bind) never compacted a Run or deleted a calls file. It now runs once at start and then about daily (while the host is awake) on its own, and stops at shutdown. Its failures (unreadable windows, unrecordable totals, an unlistable calls directory, a panic) now reach the diagnostic sink. A window you change waits for the next pass; the Run listing follows it at once.
> - **`PUT /v0/retention` refusals carry `error.code` `invalid-retention`** for every refused body: a negative or non-integer window, a wrong type, an unknown field (all `422`), malformed JSON (`400`) and a missing content type (`415`), as `0` already did (`400`).
> - **A panic in crash detection reaches the diagnostic sink.** A panic in the poll that watches agents for crashes, in a delayed restart, in the provider-host refresh for Shims, or in the reaper's own task used to leave only the panic hook's line on stderr: a Service Host or an embedder with its own sink saw nothing, and an agent that crashed afterwards was neither noticed nor restarted. Each now emits a diagnostic on the sink installed at the time. A panic that poisoned the engine's state (every later command fails) says so once, tells you to end the host's process and start it again, and stops crash detection instead of panicking four times a second. Otherwise a poll or refresh panic is reported once per stretch of repeats and its end again, with the count; each restart that panics is reported with the agent's name and how to check it; and a refresh whose push did not finish is pushed again.
> - **The unattributed Run is compacted like any ended Run.** Only the legacy Run (the pre-proxy agent's Run the legacy root route serves) is exempt; the docs said the unattributed Run was. Ruled and pinned by a test.
> - **The calls file rolls at the first write after the UTC date changes,** not at midnight, and carries only this process's open calls; the docs now say so.
> - **Engine surface (breaking within 0.12.0):** `ended_run_cutoff(now, run_retention_days: u64)` takes the stored Run window (it used a fixed seven days while the listing read the stored one); pass `Engine::retention`'s `settings.run_retention_days`.

> **Shipped in v0.12.0 — the sweep leaves paused and held Runs alone (hekma-engine 0.12.0).**
>
> Fixed:
>
> - **A budget pause no longer expires on its own.** A wire Run whose budget breached under `pause` kept the status `active` while its calls waited. If its client gave up, the sweep marked the Run silent after 15 minutes and ended it after 60, revoking its keys, and the client's next call opened a new Run with a fresh per-run budget. The sweep now skips any Run under a hold or a `pause` latch, on itself or on a Run above it, until someone lifts it.
> - **Holding a Run holds the Runs beneath it.** `hekma hold` set only the Run you named to `held`; its existing wire children stayed `active` and were swept while their calls waited. They are now set `held` too (cause `parent-paused`), and `hekma release` sets them back to `active` (`parent-resumed`) unless something else still holds them. Releasing a Run whose ancestor is still held leaves it `held`.
> - **Pausing an agent holds its silent children.** A child Run already `silent` when its agent was paused stayed `silent` and was ended while the agent was paused. It is now set `held` with the others. Resuming the agent no longer sets `active` a child that an Operator holds.
> - **A released Run gets a fresh idle window.** After a release, a resume or a raised or reset ceiling, the freed Runs count the release as their last activity, so a Run parked for hours is not marked silent at the next sweep. A Lease that lapsed while the Run's calls waited is renewed for one Lease term from the release.
> - **Releasing a Run whose held ancestor has ended is no longer refused.** (A held Run that ends now ends the Runs beneath it: see "ending a Run ends every Run beneath it" above.)
> - **The refusal to release a child held from above names the right fix.** Under a running agent's Run that an Operator holds, it says to release that Run (`hekma release <run-id>`), not to resume the agent.

> **Shipped in v0.12.0 — sweep settings and the `going-silent` Anomaly (hekma-engine 0.12.0).** `hekma run sweep` (and `GET`/`PATCH /v0/sweep`, Operator only) shows and changes the idle window (default 15 minutes), the silent window (default 60 minutes) and the scope: `wire` (default) or `wire-and-children`, which also sweeps child Runs opened with `hekma run open` that hold no Lease. A change applies at the next sweep tick, within 5 seconds; each window must be between the 5-second sweep interval and 30 days (`400 invalid-sweep`). A Run the sweep marks `silent` carries the new `going-silent` Anomaly and `silent_ends_at`, the time it ends unless it shows activity first, in `hekma ps` (a note line), `hekma run show` (ENDS), Run documents and the `status-changed` event; `hekma.run.anomalies` counts it, and a call, heartbeat or renewal clears it. `hekma ps`'s ANOMALIES column is at least 12 characters wide. The one upgrade note is the schema: `state.db` migrates one way to schema 30 (the stored settings). Engine surface within `hekma-engine` 0.12.0 (no version bump): `Anomaly::GoingSilent`; `silent_ends_at` on `RunEvent`, `RunView` and `RunSummary`; `Engine::lease_settings` and `set_lease_settings`, `LeaseSettings`, `LeaseSettingsChange`, `LeaseSettingsError`, `SweepScope`.

> **Shipped in v0.12.0 — fixes to the metering proxy beyond loopback (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **The proxy's address is the one it is bound to.** `--metering-listen [::1]:4693` names `http://[::1]:4693` in the started notice, `control.json`, `GET /v0/proxy`, `hekma binding show`, `hekma proxy show`, `proxy set --json` and a supervised agent's base URL (it named `127.0.0.1`, which that bind refuses).
> - **Behaviour change: beyond loopback only `0.0.0.0` and `[::]` are accepted.** Supervised agents reach the one listener on `127.0.0.1`, so a single interface's address is refused at start (exit `2`). A wildcard whose `127.0.0.1` does not reach the proxy (`[::]` where it takes only IPv6, as on Windows by default; or another process holding `127.0.0.1:<port>`, which would receive the agents' calls) does not start the proxy: like a taken port, the host keeps running, says why in the started notice and `GET /v0/proxy`, and refuses `engine-observed` starts. Hekma checks this at start with a connection of its own, which is never a proxied call.
> - **No invented public address.** Without `--proxy-public-host` the started notice says it has no address to show, and `public_url`, `metering_proxy_public_url` and `hekma binding show`'s remote line are left out (they read `https://0.0.0.0:<port>`).
> - **A taken port names the address asked for** (`could not listen on [::1]:4693`), not always `127.0.0.1`. The port-squatting note no longer recommends socket activation, which Hekma does not support.
> - **`401 hekma_credential_revoked` names the credential** (a Run Key, or a proxy-access credential). Its type, code and status are unchanged.
> - **`401 hekma_unknown_credential`'s message** now reads "Check the Run Key or proxy-access credential you were given" (it said only "Run Key"). Its type, code and status are unchanged.
> - **`--proxy-public-host` takes a bare host name or IP address**: a scheme, port, path or IPv6 zone is refused (exit `2`), and a bare IPv6 address is bracketed in the URL.
> - **TLS keys.** A key Hekma cannot use is named as such, not blamed on the certificate. An EC key with explicit curve parameters (macOS's LibreSSL `openssl`) is refused with the command that makes a usable one; EC P-256 and P-384 keys in PKCS#8 and SEC1 form load.
> - **Docs.** The proxy-access credential reads all four API-key slots (as a Run Key does) and draws its own binding's custodied key; the custody pages now say so.
> - **Engine surface (breaking within 0.12.0):** `ProxyStartError::Bind` carries `addr` (not `port`) and `kind`; `ProxyStartError` gains `BindMissesLoopback`, `Ipv6OnlyWildcard` and `LoopbackHeldElsewhere`.

> **Shipped in v0.12.0 — what a detached agent survives, and doc corrections (hekma-engine 0.12.0).**
>
> - **`hekma agent start --detach` now says what a detached agent survives:** a crash or a kill of the host. A normal host stop (SIGTERM, SIGINT) stops it like any other agent, unless it runs in its own Shim with Handoff Mode on, and an in-place upgrade (`hekma serve --upgrade`, `hekma self-update`) stops it unless it runs in its own Shim. The notice and `--help` said it kept running "even if that host exits". The `detach` body of `POST /v0/instances/{name}/start` and the docs now say the same.
> - **Fixed: the remedy for a Run held by its parent named `hekma run release`,** which does not exist. It now names `hekma release <run-id>`.
> - **A stalled `hekma serve --upgrade` says where the host's note is:** `serve.log` for a host a `hekma` command started, the terminal for a host started with `hekma serve`.
> - **Docs corrected:** which Control API errors carry `error.code` (authentication adds one on every route, and the calls, Policy, custody-refused start and sweep routes have their own); a refused upgrade prints the host's reason and does not point at `serve.log`; the Run Keys page says the bypass provider-host list is re-composed within one poll when a binding, an upstream or a custody origin changes; the started notice names reconnected detached agents after a restart, and the `took over` notice after an in-place upgrade.

> **Shipped in v0.12.0 — host lifecycle: docs and records that say what the host does (hekma-engine 0.12.0).**
>
> - **`hekma-host` takes `--handoff`, `--no-handoff`, `HEKMA_HANDOFF` and `HEKMA_SHIM=1`,** resolved by the code `hekma serve` uses, and is its own Shim program (the hidden `hekma-host shim`), so a container on `hekma-host` can use the Shim and Handoff Mode. It still takes no `--upgrade`. Because it now reads `HEKMA_HANDOFF` and `HEKMA_SHIM`, an inherited invalid `HEKMA_HANDOFF` makes it exit 2, and an inherited `HEKMA_HANDOFF=off` changes what the next host does with its agents after a crash (it stops them).
> - **`GET /v0/host` and `POST /v0/host/upgrade` carry `schema_version`** like every other route (additive). `GET /v0/host`'s `recovery` now has the event's shape, `kind: "recovery"` included.
> - **Detached starts are surfaced:** the started notice names the detached agents the host reconnected to after a restart or a crash (after an in-place upgrade, the new host's `took over` notice names them), and reconnecting to them records a `recovery` event of its own, even when nothing else was reconciled. The event counts them in the new `runs_detached` (not in `runs_adopted`). A crash cleanup still never stops them. A host restarted while a detached agent runs therefore records one `recovery` event per start; an in-place upgrade records none.
> - **Fixed: a call released from a hold but still in flight when the host is killed** closes at the next start as `crash` with disposition `pass` (it closed as `hold` with `hold_end: crash`, though the hold had ended). **A call parked across UTC midnight** still closes as `hold`: the daily roll of the calls store now carries the hold mark (it closed as `pass`).
> - **Fixed: the daily roll and the dead-owner absorption of the per-call files** wait for the other file's lock, and say so on stderr when a moved open call could not be removed from the old file (a later start could otherwise close it again as `crash`).
> - **Docs corrected:** a Shim-held agent survives only a crash or a kill, and a normal stop, `hekma self-update` and `hekma serve --upgrade` without Shims stop the agents the host holds directly; `HEKMA_SHIM` is on only for exactly `1`; `hekma serve --upgrade` with no host exits `2`, and a refused upgrade, or no successor within 150 seconds, exits `1`; the bypass provider-host list is re-composed within one poll of a change; a crash cleanup that outlasts the stop window ends `stop-forced`; the `recovery` event and its notice also follow a normal Handoff Mode stop; the usage loss bound is not 5 seconds: a hard kill loses the writer's batch being collected (250 ms or 512 records) and what is queued behind it, and a power loss can lose committed transactions too.

> **Shipped in v0.12.0 — CLI output and per-call record fixes (hekma-engine 0.12.0).**
>
> - **`hekma calls list` keeps what you copy.** The table no longer cuts a call id, a run id or a start time: a narrow terminal takes the width from OUTCOME, MODEL and TOKENS first (and wraps a row rather than clip an id), so the table can now be up to 160 columns wide (the other tables stop at 132). The TOKENS header reads `TOKENS in/out` (it was `TOKENS (in/out)`). STARTED reads to the whole second, in UTC; `show` and `--json` carry the microseconds. A page the scan budget stopped and that found nothing no longer says "no calls match".
> - **`from` and `to` take any RFC 3339 offset** on `hekma calls list` and `GET /v0/calls` (`2026-11-30T09:00:00+01:00` is `08:00:00Z`). The old parser took UTC only as `Z`, `z` or `±00:00` and refused every other offset. The `filters` the JSON echoes show them as the UTC instant (`2026-11-30T08:00:00.000000Z`), so a consumer compares like with like. On the wire, percent-encode an offset's `+` as `%2B`; a bare `+HH:MM` ending the value is accepted too, though a query string decodes the `+` to a space. An instant past `9999-12-31T23:59:59Z` once read in UTC is refused as `invalid-time`. A malformed `--token-id` / `token_id` (not 12 lowercase hex characters) is refused as `invalid-filter` (exit 2) instead of listing nothing; the message never repeats it. The `invalid-filter` and `invalid-time` messages now name the parameter and what is accepted.
> - **`hekma ps` shows `held (3 calls, oldest 12s)` whole** in STATUS (it printed `held …`).
> - **`hekma run show`, `run open` and `run close` print `—` for the dollars of a Run no Rate prices,** not `$0.00 (estimated)`.
> - **`hekma proxy set --json` prints the same shape as `show --json`** (`url` and `port` included; with no proxy running, the recorded port, as `show` prints it; a proxy bound to `[::1]` shows `http://[::1]:<port>` in both), and under a host started with an identity-header flag its first line says the change applies from the next start without the flag.
> - **Messages that were wrong now say what is true:** `agent config set NAME provider.api_key <raw key>` names a raw key and points to `secret:NAME` (it named the mask `secret:****`, which was never typed); a refused custodied start no longer ends in two full stops, and neither do the missing-secret, engine-observed and `--detach` refusals; `hekma binding create --help`, `binding route add` and its result, the binding's custodied-key note, `hekma run open --help` (`--breach-action`) and the lifecycle verbs' help no longer say custody, reroute or wire hold are not available yet; `pause` on an observed Run says why it cannot act ("an observed Run", not "a observed").
> - The call record's `disposition`, `outcome` and `status_class` JSON spellings are now pinned by tests, in the engine and on `GET /v0/calls`.

> **Shipped in v0.12.0 — after a crash, the next host does what the dead one asked (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Each Service Host records its Handoff Mode in the state directory** before it adopts anything: on, off, or not chosen.
> - **After a crash, the next host acts on that record.** With `--handoff` it reconnects to the dead host's agents. With `--no-handoff` it stops each one the ordinary way, and their Runs end with the new cause `engine-crash`, named in the started notice. With no mode chosen (the default), or no record, it adopts them as before. Detached starts are never stopped.
> - **A call parked at a hold when the host is killed** closes at the next start as `disposition: hold`, `hold_end: crash` (it used to read as a plain `pass`). The calls store moves to its schema 3: an additive `held_at` on open calls.
> - **Fixed: per-call records in `--json` and `/v0/calls` use the documented values.** `outcome`, `disposition` and `status_class` printed Rust-style names (`"Crash"`, `"Pass"`, `"TransportError"`). They now print `crash`, `pass` and `transport-error`, as the docs and the CLI filters always said.
> - **An agent the dead host was still starting is never left `starting`.** If it is alive, the next host marks it `running`. If its adapter declares a readiness probe, the cause `adopted-unconfirmed` names the probe whose answer died with the host. `TransitionCause` gains `AdoptedUnconfirmed`.
> - **A `recovery` event** sums up each host start that reconciled something: the dead host's mode, the agents kept and stopped, the Shims found gone, and the proxied calls closed as `crash` or `recovered`. A start that found nothing records none, and neither does an in-place upgrade. OTLP exports ignore it.
> - **A Shim that dies no longer makes its live agent look crashed.** The host holds the agent directly from then on (no stdin; it no longer outlives the host), notes it, and never starts a second copy. An agent that died with its Shim is recorded as an exit whose code is unavailable.
> - **Engine surface (breaking within 0.12.0):** `TransitionCause` gains `EngineCrash` (`engine-crash`). `EngineEvent` gains `Recovery` (`RecoveryEvent`, `RecoveryPosture`, `RecoveryChange`). Additive: `EngineOptions::host_posture` (`HandoffPosture`), `Engine::host_recovery` (`HostRecovery`, `PreviousHost`), `Engine::clean_up_after_crash` and `Engine::commit_recovery`. `state.db` migrates one way to schema 29.

> **Shipped in v0.12.0 — Handoff Mode and in-place upgrades, a preview (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`hekma serve --handoff`** (or `HEKMA_HANDOFF=on`): when the host stops, agents running in their own Shim are released instead of stopped. They keep running, and the next host reconnects to them. Agents held directly are still stopped. Off by default; `--no-handoff` keeps the drain.
> - **`hekma serve --upgrade`** (and `POST /v0/host/upgrade`, Operator only) hands the running host over in place to the `hekma` binary now installed, on Unix. The new host connects over an owner-only socket with a one-time token; until it does, nothing stops. The old host then releases its Shim-held agents and hands over the metering proxy's listening socket (never closed, so no connection is refused) and its host lock. The new host reconnects to every agent and serves, and only then does the old one exit.
> - **`hekma self-update` moves the running host onto the new binary in place** after a successful update (Unix), as `hekma serve --upgrade` does. With no host running it asks nothing; if the host cannot upgrade, the note says to restart it. `--no-restart` replaces the binaries only.
> - **The service-manager check.** When agents run in their own Shim, the started notice says whether the service manager keeps them running when the host stops. Under systemd it reads the unit's `KillMode`: `process` or `none` is `verified`, while `control-group` or `mixed` is `unsafe` and gets a warning. Under launchd it reads `AbandonProcessGroup`, and in a container it is `unsafe` when the host is PID 1; on Windows, and wherever Hekma cannot tell, the answer is `unverified`, with how to check. `GET /v0/host` (Operator only) carries the answer with the host's mode. Hekma never refuses to start on it.
> - **Not yet:** rolling back once the hand-over has happened (if the new host fails then, the agents keep running and the next `hekma` command starts a host that reconnects), the Windows check, and Windows hand-over. The launchd and container checks shipped in 0.12.0 too; a binary replaced at the same path, and an upgrade under systemd `Type=simple` or as a container's PID 1, are not proven by a run.
> - **Engine surface (additive):** `Engine::shutdown_for_handoff`, `Engine::shutdown_for_upgrade`, `HandoffShutdown`, `MeteringProxyOptions::inherited_listener` (`InheritedListener`), and the `handoff` module. No schema change.

> **Shipped in v0.12.0 — bypass detection, a preview for agents in their own Shim (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Each Shim watches its agent's process tree** every 5 seconds for established TCP connections to a known provider host: the built-in provider hosts, every endpoint binding's upstream, every open Run's upstream and every origin pinned beside a held key. Hekma resolves the hosts (every 60 seconds, keeping the last good addresses) and hands the list to each Shim; the Shim compares address and port. Linux and macOS; Windows Runs stay `unreported` until agents run in a Shim there.
> - **On a Run with key custody on, a finding is the `bypass` Anomaly,** shown as `bypass[<host>]` in `hekma ps` and counted by `hekma.bypass.detected` (OTLP v2, by `hekma.provider.host`, depth and allow-listed labels, the Run as exemplar). With custody off, or no wire path, it is informational: a note naming the host and why direct calls are expected. Detection never stops, pauses or fences a Run.
> - **Never clean without checking.** Every supervised Run carries its detection state — `active`, `unavailable` with the reason, or `unreported` — in `hekma run show` (`BYPASS`) and `--json` (`bypass: {detection, reason?, hosts, informational?}`).
> - **A signal, not a guarantee:** another proxy or VPN, HTTP/3, a connection shorter than the interval, a process outside the tree and shared CDN addresses are the documented limits.
> - **Events:** `bypass-detected` (once per host per Run, at most 8 hosts) and `bypass-detection-changed` Run events.
> - **Engine surface (breaking within 0.12.0):** `Anomaly` gains `Bypass`; `RunEventKind` gains `BypassDetected` and `BypassDetectionChanged`; `RunSummary` and `RunView` gain `bypass` (`BypassView`). The Shim protocol moves to 1.1 (additive; a 1.0 Shim keeps working and reports nothing). `state.db` migrates one way to schema 28.

> **Shipped in v0.12.0 — the Shim, part two: agents in their own Shim, a preview (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Off by default.** With `EngineOptions::shim_exe` set (and `hekma serve` with `HEKMA_SHIM=1`), each supervised agent is launched through its own Shim. The agent then outlives the engine, and the next engine reconnects to it. Unix only; ACP agents stay held directly.
> - **Dropping an engine does not stop a Shim-held agent;** only an explicit stop or `shutdown` does.
> - **Engine surface (breaking within 0.12.0):**
>   - `EngineOptions` gains `shim_exe`;
>   - `SpawnRecord` gains `shim` (`ShimRecord`);
>   - `state.db` migrates one way to schema 27.

> **Shipped in v0.12.0 — reconciliation: confirmed usage beside the estimate (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`hekma run reconcile <run-id> --input N --output N [--cached N] [--dollars D] [--source provider|host] [--ref ID]`** and **`POST`/`GET /v0/runs/{id}/reconciliation`** (Operator only) submit a Run's confirmed totals, from the provider's invoice or your gateway.
> - **Stored beside the estimate, never over it.** The newest submission is the Run's `reconciled` figure. `hekma run show` and the Run document (`reconciled: {current, submissions, drift}`) label each figure and report the drift.
> - **Retries are safe:** the same reference and figures change nothing, and the same reference with other figures is `409 reconciliation-conflict` (exit `4`). Without `--ref` the CLI builds the reference from the figures, `--source` and `--note`, so a changed note or source is a new submission, not a conflict.
> - **Who is recorded:** every submission through the CLI or the Control API is `submitted_by: "operator"` (the API has no separate Host credential); `"host"` appears only for an embedder that submits as the Host.
> - **Compacted Runs:** a new reference on a Run retention has compacted is refused with `409 run-compacted` (exit `4`); a retry of a stored submission still replays, and the submissions it holds stay listed by `GET /v0/runs/{id}/reconciliation`.
> - **Drift:** `drift.cost_micros` appears whenever the newest submission carries a cost.
> - **Unchanged:** budgets keep acting on estimated figures.
> - **Events:** one `reconciled` Run event per accepted submission.
> - **Engine surface:**
>   - additive: `Engine::reconcile_run`, `Engine::run_reconciliations`, the `Reconcile*` types, and `RunView.reconciled`;
>   - breaking within 0.12.0: `RunEventKind` gains `Reconciled` and `RunError` gains `ReconciliationConflict` and `RunCompacted`.
>
>   `state.db` migrates one way to schema 26.

> **Shipped in v0.12.0 — retention and compaction (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Ended Runs are compacted.** Past the Run retention window (seven days by default) an ended Run with no open descendant is reduced to its run id, usage totals, labels, end cause, Control Depth and timestamps; its other detail is deleted. Its usage still counts on every ancestor, and its usage records, events and outbox rows stay. `hekma run show` answers a compacted Run's summary (`--json`: `compacted_run`). The Service Host compacts when it starts and then daily, in bounded batches, with one diagnostic line per pass.
> - **Per-call records rotate daily** (`calls/<UTC date>.db`, a call in flight moving with the head so its record lands in one file) and a file past the calls window (seven days) is deleted whole, never one holding a call in flight. Opening a store now closes the calls a dead host left open in older files too.
> - **`hekma run retention [--runs N] [--calls N]`** and **`GET`/`PUT /v0/retention`** (Operator only; `400 invalid-retention` outside 1 to 3650 days). The Run window is also `hekma ps`'s ended-Run window, which used to be a fixed seven days.
> - **Writes no longer slow down as Runs accumulate.** A Service Host used to re-read every open Run after each of its own commits, about 1 s per write at 100,000 Runs. It now reloads only when another process commits. Compaction no longer walks every open Run for each candidate. A new benchmark (`perf-budgets --run-scale <N>`) checks the first `hekma ps` page and the cost of a write at 100,000 Runs on every change, and a 1,000,000-Run rung is recorded in `docs/testing.md`.
> - **Lock timing for diagnosis.** `Engine::set_lock_timing` and `Engine::lock_hold_stats` record how long each call site holds the engine's two locks. This is additive, and off by default.
> - **Publishing Run changes no longer copies every open Run.** The data path's Run snapshot keeps its maps as a shared base plus small shared change layers, folded periodically, so a commit that changes a few Runs costs the same at a hundred open Runs or a million. Nothing about what readers see changes.
> - **Engine surface (additive):** `Engine::retention`, `Engine::set_retention`, `Engine::compacted_run`, and `RetentionSettings`, `RetentionChange`, `RetentionView`, `CompactionState`, `CompactedRun`, `RetentionError` with the `RETENTION_*` bounds. `state.db` migrates one way to schema 25 (24: retention; 25: two indexes).

> **Shipped in v0.12.0 — the Shim, part one (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Internal, nothing changes yet:** a hidden `hekma shim` command and the `hekma-engine::shim` module add the Shim, the small supervisor that will own each supervised process so it survives the engine. The supervisor does not use it yet; agents start, stop and adopt exactly as before. A `shim-host-key` file (owner-only) is created in the state directory only when a Shim is used.
> - **Engine surface (additive):** the public `shim` module (`run`, `connect`, `socket_path`, the `proto`, `secret`, `server` and `client` submodules) and `backends::shim_listen`/`shim_connect` (Unix; Windows returns unsupported until the named-pipe transport lands). No schema change.

> **Shipped in v0.12.0 — `otlp-metrics v2`: telemetry grouped by depth, Policy and labels (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **v2 is the default exposition.** `hekma.run_id` leaves every data point; series group by `hekma.control_depth`, `hekma.policy` (on breaches: the Policy that supplied the breached limit, `default`, or `explicit`), `hekma.instance` (the 256 most recently observed) and the label keys you allow-list with `--otlp-label-keys` (none by default; each key capped at `--otlp-label-cardinality` distinct values, default 200, past which values fold into `__hekma_overflow__`). Per-Run detail rides exemplars: the 8 most recent distinct Runs, `hekma.run_id` only.
> - **Runs Hekma did not start export too** (wire and observed Runs).
> - **New families:** `hekma.run.anomalies`, `hekma.calls.unscented`, `hekma.telemetry.received`, `hekma.otlp.folded`.
> - **`https://` collectors** are supported, with `--otlp-ca-file` for a root of your own.
> - **`hekma.run.anomalies` counts gains, not state.** A Run already open when the exporter starts (every open Run, after a host restart) is counted only for the flags it gains afterwards, never the ones it already had.
> - **Cumulative on the wire.** Every sum and histogram, in v1 and v2, carries `aggregationTemporality: 2` (CUMULATIVE). Earlier builds of main wrote `1`, which OTLP defines as DELTA, on sums and nothing on histograms, so a collector that honours the field would have read running totals as deltas (no release shipped an exporter).
> - **Deprecation:** `otlp-metrics v1` stays selectable with `--otlp-exposition v1` for at least one minor release and is removed only in a major release. Dashboards grouping by `hekma.run_id` move to depth, allow-listed labels and exemplars; see the migration notes in `docs/telemetry.md`.
> - **Engine surface (additive):** `UsageUpdateEvent` gains `control_depth`, `policies` and `labels`; `BudgetBreachEvent` gains `control_depth`, `policy` and `labels` (absent on older events; they are on `/v0/events` and in the export outbox too, and `labels` holds Caller labels as well as bound ones); new `Engine::export_counters`, `Engine::note_telemetry_points` and `ExportCounters`.

> **Shipped in v0.12.0 — the metering proxy beyond loopback (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **A wider bind:** `--metering-listen` takes an `IP:PORT` beside a bare port (an IP literal; a host name is refused). Beyond loopback it requires TLS through the new `--proxy-tls-cert` and `--proxy-tls-key` (exit `2` without them, before anything opens); `--proxy-public-host` names the address clients use. It stays one listener: a connection from this machine keeps every loopback rule and may speak plain HTTP, so supervised agents are unaffected.
> - **Every call from another machine authenticates** before its body is read: the binding's proxy-access credential (`hk_pxy_`) in the API-key slot, scoped to its binding's prefix, swapped for the binding's custodied key and never forwarded; or a Run Key of a Run Hekma did not start. A supervised agent's Run Key from another machine is unknown. Proxy-access calls are unscented under Scent-Check.
> - **Two new `proxy-wire v1` rows:** `401 hekma_authentication_required` and `403 hekma_credential_out_of_scope`.
> - **Behaviour change:** the TLS certificate and key files, for the proxy and for the Control API's `--tls-cert`/`--tls-key` alike, must be readable only by their owner (mode `0600` on Unix); a looser file now refuses the start.
> - **Started notice:** the proxy's address beyond loopback, a note while no proxy-access credential is active, and on every bind a line on whether other users could take its port. `GET /v0/proxy` gains `bind`, `tls` and `public_url`; `control.json` gains `metering_proxy_public_url`; `hekma binding show` prints the address for other machines.
> - **Engine surface (breaking within 0.12.0):** `MeteringProxyOptions` gains `bind`, `tls` (`ProxyTls`) and `public_host`; `ProxyInfo` gains `bind`, `tls` and `public_url`; `ProxyStartError::NonLoopback` becomes `NonLoopbackWithoutTls`; new `check_owner_only_file`, `restrict_to_owner`, `interactive_users_hint` and `Engine::proxy_access_active`. No schema change.

> **Shipped in v0.12.0 — the identity-header switch and Hekma in front of a gateway (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **A stored switch:** `hekma proxy set identity-headers on|off` (and `PATCH /v0/proxy`, Operator bearer only) turns the outbound `x-hekma-run-id` and `x-hekma-labels` headers on or off for every forwarded call. It is stored in the state directory, so an auto-started host reads it, and it applies to the very next call with no restart. One `proxy_setting` event per change. `hekma proxy show` reads it without starting anything; `GET /v0/proxy` gains `identity_headers`, `stored_identity_headers` and `forced_by_flag`.
> - **Per binding:** `hekma binding set <name> --identity-headers on|off|inherit` (the binding's `identity_headers` field) wins over the stored setting; `inherit` follows it again.
> - **Per run:** `hekma serve --identity-headers` joins `--no-identity-headers`; either overrides the stored setting until that host stops, is never stored, and the started notice says when it disagrees. Passing both is a usage error.
> - **Unchanged:** the header names, what they carry (the Run's id and labels, never content or a credential), the default (on) and the strip rule for a client's own `x-hekma-*` headers.
> - **New page:** `docs/gateways.md`, Hekma in front of LiteLLM, Portkey or a similar gateway, with two example recipes.
> - **Engine surface (breaking within 0.12.0):** `MeteringProxyOptions.identity_headers` is now `Option<bool>` (`None` follows the stored setting); `EngineEvent` gains `ProxySetting`; `BindingSpec`, `Binding`, `BindingPatch` and `BindingEvent` gain `identity_headers`; new `Engine::proxy_settings` and `Engine::set_proxy_identity_headers`.
> - `state.db` migrates one way to schema 23.

> **Shipped in v0.12.0 — hold, release, reroute and reject at the metering proxy (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Four new verbs:** `hekma hold`, `hekma release`, `hekma reroute --via <binding>/<route>|--off` and `hekma reject`, on one Run or a Selector (`--dry-run`, `--yes`, `--json`), and `POST /v0/runs/{id}/hold|release|reject|reroute` with set forms on the Control API (Operator or Host bearer only). Each sets or clears only its own reason; a reason applies to the Run and every Run beneath it.
> - **What a call gets:** reject first (a breach latched under `block` or `stop` answers `402 hekma_budget_block` as before; an Operator's reject answers the new `402 hekma_run_reject`; safe methods pass), then hold (parked in arrival order, re-checked against the current state when released — a revoked key, an ended Run, `enforce` or a reject refuses it), then reroute (forwarded to the route's upstream; a route's own custodied key is used, and a held key never leaves its pinned origin), else pass.
> - **New `proxy-wire v1` rows:** `402 hekma_run_reject` (non-retryable), `503 hekma_hold_full` (retryable; each Run holds at most 32 calls, `MeteringProxyOptions.max_held_per_run`), `503 hekma_hold_interrupted` (retryable, a graceful stop).
> - **Breach Actions at wire depth:** a latched `pause` now holds a wire Run's calls and a latched `stop` refuses them, until the ceiling is raised or reset; the `depth-fallback` Anomaly remains only with no wire path. A child Run with a wire path accepts its own `pause`, `stop` and `block`.
> - **Lifecycle verbs on wire Runs:** `pause`, `resume`, `stop` and `drain` on a Run that owns no process hold, release, or reject and end its calls, with a note. `resume` or `release` on a child held only because an ancestor is held or paused is refused (`409 verb-unavailable`, naming the ancestor); once nothing above holds it, it releases.
> - **Visible:** a held Run shows `held` and, on `hekma ps`, its parked count and the oldest wait; Run documents and listing rows carry `dispositions`, `held_calls`, `oldest_held_at` / `oldest_held_age_secs` and `last_hold_end`; per-call records carry the disposition and `hold_end`. A new Run event, `disposition-changed`.
> - **Governance vectors stay 1.4.0;** the two wire-depth `pause`/`stop` cases now execute (`policy-wire-pause-holds-at-wire-depth`, `policy-wire-stop-rejects-at-announced-depth`; 79 cases, new checksum). The verb × depth fixture marks 12 more cells delivered.
> - **One-way upgrade.** The first open migrates `state.db` to schema 22 (`run_dispositions`, and the held-call columns on `runs`).
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `Engine::set_disposition` and its `Blocking` twin, `DispositionVerb`, `DispositionOutcome`, `disposition_for`, `RunEventKind::DispositionChanged`, `MeteringProxyOptions.max_held_per_run`, and the new `RunView`/`RunSummary` fields.

> **Shipped in v0.12.0 — inbound OTLP: `observed` Runs from their own telemetry (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`POST /v1/metrics` on the Control API listener**, OTLP/HTTP+JSON only, under a binding's announce credential (an active operator bearer, Run Key or refresh credential is `403`; no credential, an unknown one, a proxy-access credential, a revoked announce credential, Run Key or refresh credential, a used refresh credential and a supervised Run's key beyond loopback are `401`). Always on; inert until an announce credential is issued.
> - **Exactly three inputs are read:** the resource attribute `hekma.run.external_id`, `hekma.label.*` Caller labels (a key the binding sets is skipped), and cumulative `gen_ai.client.token_usage` by `gen_ai.token.type` (`input`, `output`, `cached`; the point's `gen_ai.request.model` prices it and is never stored), as a **histogram** (its `sum`, the form the GenAI conventions define) or a **sum** (`asInt`, or a whole-number `asDouble`); where a sum and a histogram carry the same token type, only the sum is read. Delta series are skipped and counted, not summed: a delta cannot be told from a retry. Nothing else is stored.
> - **The third announce channel.** The identity is claimed beneath the credential's binding (one identity, one Run across the header, the endpoint and telemetry), created at depth `observed` or renewed, with a Lease and **no Run Key, ever**. Telemetry never moves a Run's depth.
> - **Counted once.** The last cumulative value per Run and token type is stored; only the increase becomes a usage row (`metering_source: "telemetry-reported"`, always estimated), in the same transaction, so a retried batch records nothing twice. A lower value re-bases (so an older batch that arrives after a newer one counts again; send batches in order). A post with no readable point renews no Lease.
> - **Budgets at `observed`:** telemetry usage counts; `warn` executes; a Policy's `block`, `pause` or `stop` acts as `warn` with the `depth-fallback` Anomaly. A Run whose calls pass through the metering proxy keeps per-call metering: its telemetry is skipped and reported in `partialSuccess`, never summed.
> - **Answers:** `200` (with `partialSuccess` and fixed messages for skipped points), `400`, `409 too-many-children`, `413` over 4 MiB, `415` when the `Content-Type` is not `application/json` (a Collector translates protobuf and gRPC), `503` with `x-should-retry: true`. Bounds: 8 resources and 64 token-usage points per batch, 16 labels.
> - **Governance vectors stay 1.4.0** and gain three `policy-observed-*` cases appended after every earlier case (79 in all; new checksum).
> - **One-way upgrade.** The first open migrates `state.db` to schema 21 (`telemetry_counters`).
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `Engine::ingest_telemetry` and its `Blocking` twin; `TelemetryReport`, `TelemetryPoint`, `TelemetryTokenType`, `TelemetryOutcome`.

> **Shipped in v0.12.0 — announce and Leases: Runs for clients Hekma did not start (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Two announce channels, one identity.** A proxied call carrying `x-hekma-announce: <id>` claims `<id>` beneath its binding (labelled or not), or a child beneath a Run Key or Run route; `POST /v0/runs/announce` claims it beneath the presented announce credential's binding (`{"external_id", "labels"?}`). Both use the namespaces `x-hekma-run` hints use, so a Run discovered on the wire and announced later stays one Run (depth `wire → announced`, one `depth-changed` event). An announce wins over a hint on the same call.
> - **Issued once per Run.** The announce that creates a Run returns its Run Key and refresh credential once: in the `201` of the endpoint, or in the new `proxy-wire v1` response headers `x-hekma-run-key` and `x-hekma-refresh` on the announcing call (whatever status it answers, a fenced `402` included), with `cache-control: no-store`. Announcing an open identity again renews it and updates its Caller labels (`200`, no headers) and issues nothing, so a revoked key stays revoked. The endpoint's key can draw key custody; the header's never does.
> - **Leases and `silent`.** An announced Run holds a Lease (60 s), renewed by every attributed call, a refused one included, and by the new `POST /v0/runs/{id}/heartbeat` (`204`; `409 run-ended`). The Service Host that owns the metering proxy sweeps every 5 s: a lapsed Lease, or 15 minutes without traffic for a wire Run with no Lease, marks the Run `silent` (one `status-changed` event); 60 minutes silent ends it with cause `silent-window`, its keys revoked at once. Silence never stops anything, and its next call or heartbeat brings it back. A binding's Run and the unattributed Run end this way too and are recreated by the next call. Supervised Runs are never swept, and neither are child Runs opened with `hekma run open` or `POST /v0/runs` (they hold no Lease and end when closed or when their parent ends) unless the sweep scope is widened to `wire-and-children`; a heartbeat on one records activity and grants no Lease.
> - **The authority matrix opens.** The announce credential (`hk_ann_`) announces beneath its binding and heartbeats or closes only the Runs it created; a Run Key heartbeats its own subtree. Every other class on the announce route is `403 forbidden`.
> - **A per-root cap.** Once a Run's whole subtree holds 1,000 open Runs, whoever opened them, a Caller cannot open or announce another (`409 too-many-children`; the header channel stays on the parent instead). The Operator and Hosts are not refused.
> - **Scent-Check:** an announcing call is served under every mode, `enforce` included; under `shadow` the announced Run gets the `unscented` Anomaly.
> - **Visible.** `hekma run show` prints LEASE and LAST SEEN; Run documents gain `lease_expires_at` and `last_activity_at`.
> - **One-way upgrade.** The first open migrates `state.db` to schema 20 (`runs.last_activity_at`, set to the upgrade's time for open Runs, `runs.created_by_hash`, and two partial indexes for the sweeper). Every open Run's idle window starts at the upgrade. No Run's status or depth changes at upgrade.
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `Engine::announce_credential`, `announce`, `heartbeat` and `close_run_by` with their `Blocking` twins; `AnnounceCredential`, `AnnounceCredentialState`, `Announced`, `LeaseActor`, `LeaseOptions` (on `MeteringProxyOptions.leases`) and its default constants; `RunError::TooManyCallerRuns`; `MAX_ROOT_OPEN_DESCENDANTS`; `RunView.lease_expires_at` and `last_activity_at`.

> **Shipped in v0.12.0 — Scent-Check Modes act at the metering proxy (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`shadow` and `enforce` are accepted.** `hekma policy create|change --scent-check <off|shadow|enforce>` and `POST/PATCH /v0/policies` store any mode; `--clear scent-check` removes it. A mode alone is a complete limits change (`PATCH /v0/runs/{id}/limits` with only `scent_check`), and `hekma budget show` lists a Caller's mode. **Breaking:** `scent-unavailable` is gone (`RunError::ScentUnavailable` and its exit and HTTP mappings are removed).
> - **The proxy acts on the mode.** A call no valid Run Key identified (a binding's Run or split, the unattributed Run, a Run route reached without its key) is **unscented**. Under the strictest mode over its Run's ancestor chain: `off` serves it; `shadow` serves it and raises the new `unscented` Anomaly on the Run (once, one `anomalies-changed` event; cleared when a re-resolution moves the Run off `shadow`); `enforce` refuses it with the new `proxy-wire v1` row `401 hekma_unscented_call`, nothing forwarded, the per-call record's disposition `enforce`. Unknown and revoked Run Keys keep their own `401`s under every mode; a latched `block` still refuses first, and `enforce` has no safe-method exemption.
> - **A Caller may tighten.** `PATCH /v0/runs/{id}/limits` takes `scent_check` from the Run's own Run Key, applied only where tighter (`403 raise-forbidden` for a lower value); the Operator sets modes on Policies (`400 invalid-request` on that route).
> - **The default is `off`, everywhere.** The default Policy stays `off`; nothing is written at upgrade. There is no per-environment default.
> - **Governance vectors stay 1.4.0** and gain three Scent-Check `policy` cases appended after every earlier case (76 in all; new checksum).
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `Anomaly::UnscentedCall`, `CallDisposition::Enforce`, `RunLimits.scent_check`; `RunError::ScentUnavailable` removed. No schema step.

> **Shipped in v0.12.0 — key custody, a preview (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it. Key custody is a **preview, not yet supported**: it becomes supported when the pending security rulings are recorded and its test criteria pass in CI.
>
> - **Hekma holds the provider key; the agent gets a Run Key.** A new unified key, `provider.api_key`, takes a `secret:NAME` reference only. With it set, custody is on by default (`provider.custody = "off"` opts out). The agent's mapped API-key variable receives the launch's Run Key and its base URL the proxy route; the real key stays in the Service Host's memory and is never in the agent's environment, arguments or Agent Home. An adapter may map `provider.api_key` to an `env` target only.
> - **Start refusals, before any state change** (`EngineError::Custody`, exit 1; `409 custody-refused` on the Control API, the remediation as its message): the same key delivered a second way (another leaf naming the secret, an `agent.<VAR>` pass-through or a launch-environment entry naming a listed provider variable), a key that does not resolve, and an origin the key cannot be pinned to. **Breaking:** an `engine-observed` agent whose provider key Hekma does not hold is now refused at start; set `provider.api_key` (with `provider.custody = "off"` for an `http` gateway), or switch the adapter to self-reported.
> - **The swap.** Only a Run Key issued to a supervised agent or a credentialed open draws the custodied key, presented in the API-key slot (`authorization`, `x-api-key`, `x-goog-api-key`, `api-key`) or in `x-hekma-run-key`. The proxy removes the client's credentials, inserts the held key once in the provider's header, sends it only over `https` to the origin pinned for the key (frozen on the Run for its life) and only to paths on the key's list (`400 hekma_path_not_allowed`), and replaces the key in responses with `hekma_redacted_key`. Pins and paths come from a `[custody.NAME]` table in the secrets file, else a built-in table of well-known providers. A changed secrets file is picked up within 30 seconds. An endpoint binding's custodied key is used the same way, and a binding whose key cannot be pinned to its `https` upstream is refused.
> - **The Host/Origin guard.** The metering proxy refuses, with `403 hekma_bad_host` and before any dial, a `Host` that is not loopback or listed with `hekma serve --proxy-allowed-hosts`, and any `Origin` not listed with `--proxy-allowed-origins`.
> - **The process environment is cleared for a custodied agent** (its declared variables and the OS basics only), and `provider.isolate_home = "on"` points its home-directory variables inside its Agent Home.
> - **Reveals are recorded.** `hekma agent config get --reveal` of a custodied key first records a `secret_revealed` event (the secret's name, never its value) through the Service Host, via `POST /v0/instances/{name}/config/revealed`, and prints nothing if that fails.
> - **On Linux, `hekma serve` marks itself non-dumpable** with a core-dump limit of 0.
> - **Custody is visible:** `hekma ps` shows it in the CONTROL column, `hekma run show` on a CUSTODY line, and Run documents a `custody` field (`on`, or `off` with `no-held-key`, `opted-out` or `pre-custody`).
> - **One-way upgrade.** The first open migrates `state.db` to schema 19 (the Run custody columns); a Run live at the upgrade shows `pre-custody` until its next launch.
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `EngineError::Custody`, `EngineEvent::SecretRevealed` with `SecretRevealedEvent`, `Engine::note_secret_revealed` and its `Blocking` twin, `harden_host_memory`, `CustodyView` with `RunSummary.custody` and `RunView.custody`, and `MeteringProxyOptions.allowed_hosts`/`allowed_origins`.

> **Shipped in v0.12.0 — per-call records for Hosts: `hekma calls` and `/v0/calls` (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Read the metering proxy's per-call records.** `hekma calls list` pages them newest first, filtered by Run (never its children), Run Key token id, outcome, disposition, status class, model, Control Depth, binding and a start-time window, with `--problems` for every call that did not pass cleanly; `hekma calls show <call-id>` prints one. The Control API serves the same document on `GET /v0/calls` and one record on `GET /v0/calls/{call_id}`, Operator bearer only, with typed refusals (`invalid-cursor`, `invalid-limit`, `invalid-run`, `invalid-time`, `invalid-view`, `invalid-filter`, `invalid-call-id`, `call-not-found`, `calls-unavailable`).
> - **What a record carries:** the call and Run ids, the presenting key's token id, the Control Depth, the binding, the disposition and outcome, the status and its class, the model, the token counts (`null` when unknown, never `0`), and the timings. Never a prompt, response, header, key or upstream address; a credential-shaped model name reads back as `[redacted]`.
> - **Bounded reads:** pages of at most 1,000 records with a cursor that never skips or repeats; a scan budget of 100,000 records a page, after which a page says `scan_limited` and how far back it searched; a calls file from a newer build, or one that cannot be read, is skipped, counted and named. Reads take no engine lock and work from a read-only open.
> - **The calls store moves to its schema 2** (two additive indexes), applied in one step by the engine that owns the proxy. A Run listing cursor and a calls cursor are refused on each other's listing (`invalid-cursor`).
> - **The perf harness gains `--calls-seed <N>`**, gating the unscoped, Run-scoped and problems first pages and the by-id probe at p99 < 1 s; CI runs it at 100,000 records.
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump, additive): `Engine::list_calls`, `Engine::call` and their `Blocking` twins; `CallsQuery`, `CallView`, `CallListing`, `CallListingDocument`, `CallFilters`, `CallRecord`, `CallError` with `code()`, the forward-compatible `CallDisposition`, `CallOutcome` and `StatusClass`, the calls cursor codec and the shared constants.

> **Shipped in v0.12.0 — one shared metering proxy, endpoint bindings and `proxy-wire v1` (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **One proxy per state directory replaces every per-agent metering listener.** `hekma serve` runs one loopback metering proxy on a **sticky** port: `--metering-listen <port>` if given, else the port recorded for the state directory, else an OS pick that is then recorded. The URL is in the started notice, `control.json`, `GET /v0/proxy` and `hekma binding show`. A taken port never hops: the host serves on, names the port, and refuses `engine-observed` starts. Loopback only; no flag widens it.
> - **The injected base URL now carries a path.** A supervised agent's `metering.base_url` is `<proxy url>/_hekma/runs/<run id>` (was `http://127.0.0.1:<port>`). Manifests do not change. A client that appends paths works unchanged; one that drops the path gets `404 hekma_no_route`, never a wrong attribution.
> - **Attribution per call:** a credential in the URL is refused; then a presented Run Key (`x-hekma-run-key`, or an `hk_` bearer), then the Run route, then the longest-matching endpoint binding, else the new **unattributed** Run. `x-hekma-run` hints name child Runs (beneath a Run Key or Run route) or split a labelled binding into per-id Runs; beneath the unattributed Run they are ignored. A Run Key in the API-key slot is refused `400 hekma_custody_unavailable` until key custody ships, so it is never forwarded upstream.
> - **Endpoint bindings:** `hekma binding create|list|show|set|delete`, `hekma binding route add|remove` and `hekma binding credential issue|revoke|list`, and `GET/POST /v0/bindings`, `GET/PATCH/DELETE /v0/bindings/{name}`, `PUT/DELETE /v0/bindings/{name}/routes/{route}`, `POST /v0/bindings/{name}/credentials` (shown once), `POST /v0/bindings/{name}/credentials/revoke` and `GET /v0/bindings/{name}/credentials` (Operator bearer only; each change is one `binding` event). Refusals carry `error.code` (`binding-invalid`, `binding-not-found`, `binding-exists`, `binding-prefix-taken`, `binding-limit`, `binding-route-not-found`, `binding-legacy-route`), and the CLI maps them onto exit 2 and 3. Per-binding announce (`hk_ann_`) and proxy-access (`hk_pxy_`) credentials are issued now; nothing accepts them yet.
> - **Outbound identity headers are on by default.** Every forwarded call carries `x-hekma-run-id` and `x-hekma-labels` (the Run's labels) to the model provider; `hekma serve --no-identity-headers` turns them off. Every `x-hekma-*` request header is stripped before forwarding, and a response carries `x-hekma-breach` while a breach is latched.
> - **`proxy-wire v1`, complete:** every response the proxy makes itself is typed JSON (`hekma_credential_in_url`, `hekma_custody_unavailable`, `hekma_bad_target`, `hekma_unknown_credential`, `hekma_credential_revoked`, `hekma_budget_block`, `hekma_run_out_of_scope`, `hekma_no_route`, `hekma_body_too_large`, `hekma_upstream_error`, `hekma_proxy_busy`, `hekma_ledger_unavailable`, `hekma_run_unavailable`) with `x-should-retry`; the static-text 502 is gone. Documented in docs/metering-proxy.md.
> - **Metered once per call.** Each call gets a call id, and its usage row is keyed by (Run, call id); a per-call record lands in the new calls store (`<state dir>/calls/`). A call that cannot be recorded is refused `503` before anything is forwarded. Calls in flight at a crash are closed at the next start as `recovered` or `crash`.
> - **`block` at every wire depth.** `block` now executes for any Run with a wire path, over the Run and every Run above it, and a latched `block` holds across a restart until a raise or reset re-arms it. `pause` and `stop` below supervised still fall back to `warn`.
> - **Upgrades.** An agent adopted from a pinned-port host keeps working through a legacy root route when it is the only one; `hekma ps` notes it. Adopted agents' base URLs survive restarts because the port is sticky.
> - **Governance vectors stay 1.4.0** and gain four `policy-wire-*` cases appended after every earlier case (73 in all; new checksum).
> - **One-way upgrade.** The first open migrates `state.db` to schema 18 (bindings, routes, binding credentials, `runs.upstream_base_url`, `usage_rollup_run` keyed by Run, `proxy_state`). An older engine refuses the migrated state dir.
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `MeteringProxyOptions`, `ProxyInfo` and the binding types (`Binding`, `BindingSpec`, `BindingPatch`, `RouteSpec`, `BindingCredential`, `BindingCredentialClass`, `BindingError` with `code()`); `EngineEvent` gains `Binding` (exhaustive public enum); `UsageEvent.instance` becomes optional and gains `call_id`; the OTLP v1 export skips instance-less usage.

> **Shipped in v0.12.0 — Run Keys: each Run's own credential (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **A Run Key per launch.** Every supervised start, and every Restart Policy relaunch, issues a fresh Run Key (`hk_run_` and 52 Crockford base32 characters, 32 bytes from the OS random source — no fallback: a failing source refuses the start before anything spawns) and hands it to the agent in `HEKMA_RUN_KEY`. An Adapter may also map the reserved `run.key` to an `env` target; a `flag` or `file` mapping of `run.key` or `run.refresh_key` is refused at registration, writing either key is refused at every layer, a hand-set value is stripped at start, and neither ever reaches `effective-config.json`. A launch's key is recognised once the launch is recorded and revoked when its process is confirmed exited; adoption changes nothing. A Run live at upgrade runs on without a key until its next launch.
> - **Child Run credentials and the Caller.** `POST /v0/runs` returns the child's Run Key and a refresh credential (`hk_ref_`) once, in the `201` only (`issue_credentials: false` opts out). A Run Key may open child Runs beneath its own Run (caller labels; at most 1000 open children per parent), close them, and tighten — never raise — limits on its subtree; anything else is `403 run-out-of-scope` or `403 forbidden`. Every Run Key request re-checks the key inside its own write.
> - **Refresh with reuse detection.** `POST /v0/runs/refresh` (refresh credential only) trades the credential once for a new pair and revokes the old Run Key at once. A used refresh credential presented again revokes the current pair of its own launch, raises the new `credential-reuse` Anomaly and answers `401 credential-revoked`; `revoke-keys` clears it.
> - **Revocation.** `hekma run revoke-keys <run-id> [--no-cascade]` (and `POST /v0/runs/{id}/revoke-keys`) revokes a Run's keys and, by default, every key issued under them; the next request presenting one is refused, and a hard kill of the host cannot undo it. A Run that ends revokes its own keys. `hekma run keys <run-id>` (and `GET /v0/runs/{id}/keys`) lists token ids, classes and states, read-only. `hekma run open --print-key` prints a child's pair once; without it the CLI issues none.
> - **Stored as hashes, shown once.** `state.db` keeps the SHA-256 of each credential and a 12-hex token id label, never a value; no read route, event, SSE frame, export row, `--json` document or log carries one.
> - **Never in a URL.** A credential in a Control API path or query is refused `400 credential-in-url` before authentication and revoked. The metering proxy refuses one with a typed `hekma_credential_in_url` `400` (`proxy-wire v1`, `x-should-retry: false`, nothing forwarded) without revoking it, since anyone on loopback could have sent it, and strips `x-hekma-run-key` before forwarding.
> - **The authority matrix per route family.** The operator bearer is refused on `POST /v0/runs/refresh`; a supervised Run's key is refused on a non-loopback `--listen` listener; `401` now carries `code` `unauthorized` or `credential-revoked`, and `403` `forbidden`. New codes `run-out-of-scope` (403), `too-many-children` (409), `credential-unavailable` (503), `credential-in-url` (400). Unrecognised presentations produce at most one diagnostic a minute, counts only.
> - **Events.** A new `credential` event kind (`issued`, `rotated`, `revoked`, `reuse-detected`), one per token per change, with a token id and never a value; the SSE Selector filter matches it by its Run; the OTLP v1 export ignores it. `limits-changed` gains `limits_layer` (`run` or `caller`).
> - **Caller limits.** A Caller action tighter than the effective one applies even where a Policy action fell back for depth; a Caller undercutting an unpriced Policy cap keeps the `unpriced-model` Anomaly; a Caller may clear its own row when that loosens nothing, and may not replace `pause` or `stop` with the cooperative `block`; an Operator clear also lifts a Caller's row; `hekma budget` and `hekma label` treat a registered agent named like a legacy run id as the agent. Governance vectors stay 1.4.0 and gain six Caller-layer `policy` cases appended after every earlier case (69 in all; new checksum).
> - **One-way upgrade.** The first open migrates `state.db` to schema 17 (`tokens` and three indexes). An older engine refuses the migrated state dir.
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `EngineEvent` gains `Credential`, `Anomaly` gains `CredentialReuse`, `RunError` gains `RunOutOfScope`, `CredentialRevoked`, `CredentialUnknown`, `CredentialUnavailable` and `TooManyChildren`, `EngineError` gains `CredentialUnavailable` (exhaustive public enums); `ChildRunRequest` gains `issue_credentials` and `RunEvent` gains `limits_layer` (struct literals need them). Additive: `Engine::authenticate`, `credential_state`, `open_child_run_as`, `close_run_as`, `set_run_limits_as`, `refresh_credentials`, `revoke_run_keys`, `revoke_exposed`, `run_keys` (async; blocking twins but `authenticate`, which is synchronous), `RunActor`, `OpenedRun`, `IssuedCredentials`, `CredentialMatch`, `CredentialSummary`, `RevokeOutcome`, `CredentialEvent`, `TokenClass`, `TokenHash`, `parse_presented`, `scan_url` and the reserved-key constants.

> **Shipped in v0.12.0 — Selectors on the lifecycle verbs and `hekma budget` (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Selectors on the lifecycle verbs.** `hekma agent stop|pause|resume|drain` and `hekma run close` take an agent (unchanged), a run id, or `--selector key=value[,…]`, with `--dry-run`, `--yes` and `--json`. On the Run that owns an agent's process the verb is the agent's own; a child Run with a wire path (one whose parent has one) has them held, released or rejected there (`pause`, `resume`, `stop` and `drain`; the hold, release, reroute and reject entry above); a child with no wire path is refused per Run, naming why (a held child's `resume` names the parent holding it), and the others still act. A set of more than one Run is listed and confirmed on a terminal only (a pipe is refused, exit 2, unless `--yes`; stdin is never read); `--dry-run` plans each Run and starts no Service Host. Every verb prints one shared results document (`{schema_version, verb, dry_run, matched, results}`); the exit code is the first failure's class with the count. `start` and `send` take no Selector.
> - **`hekma budget show|set`.** `show` reads a Run's limits — each with its source (`run`, `instance`, `policy:<name>`, `default`), usage, headroom, the Breach Action and the latches — for one Run, or, with `--selector` or no target, for the Runs `hekma ps --all` lists, paged with `--limit`/`--cursor`. `set` writes limits on the Run itself (`--tokens-per-run`, `--tokens-cumulative`, `--dollars-per-run`, `--dollars-cumulative`, `--breach-action`, `--clear`): they outrank the agent's `budget.*` configuration and every Policy, and **belong to the Run** — they end with it, and a new `start` opens a new Run without them; every result says so (`run_scoped: true` and a note). For limits every future Run should carry, use `budget.*` or a Policy. Cumulative ceilings go on an agent's own Run only (`scope-unavailable` on a child); a Breach Action the Run cannot execute is refused naming the Metering Source.
> - **A raised ceiling now lifts on a live Run, from every path.** A ceiling raised above the totals — by `hekma budget set`, an agent `budget.*`/`cost.rate.*` configuration write, or a Policy change — re-arms its breach and lifts the matching `block` fence reason at once, reason by reason (a fence holding another latched `block` reason stays up); one lowered to or below the totals breaches at once and applies the Breach Action. Before, only a Policy change did this; a raised configuration ceiling waited for the Run to end.
> - **Control API.** `POST /v0/runs/select` resolves a Selector into its Runs, each as its `GET /v0/runs` listing row, and a set token (256 random bits, hashed at rest, bound to the selecting credential, single-use, 10-minute lifetime, at most 64 pending, forgotten by a host restart), carried in the BODY of the set routes `POST /v0/runs/stop|pause|resume|drain|close`, `PATCH /v0/runs/labels` and `POST /v0/runs/limits`, which act on exactly that set and answer per Run. Per-Run routes: `POST /v0/runs/{id}/stop|pause|resume|drain` and `GET`/`PATCH /v0/runs/{id}/limits`. New codes: `set-token-not-found` (404), `set-token-expired`/`set-token-used` (409), `set-token-foreign` (403), `verb-unavailable` (409), `scope-unavailable` (400), `raise-forbidden` (403). `hekma label --selector` now acts through one set call; its `--json` document gains `verb: "label"`, and a `--dry-run`'s refusals now print on stdout as `Run <id> would refuse (<code>): <reason>`, as on every set-taking verb (they were `Run <id> not labeled: <reason>` on stderr). The set routes' results document names the verb as the CLI does (`budget` for `POST /v0/runs/limits`) and carries `dry_run: false`.
> - **Events.** A new `limits-changed` Run event carries the Run's own limits before and after (`prior_limits`, `limits`) and the actor as its cause; additive, the Run event schema stays 1. The OTLP v1 export ignores it.
> - **Governance vectors 1.3.0 → 1.4.0 (additive):** a twelfth rule tag `re-arm` and a new `rearm` case kind (10 cases) appended after the unchanged 1.3.0 set, for 63 in all; `provenance.generated_from` gains `governance::rearm`; new checksum.
> - **No `state.db` step**: Run limits use the existing `run_limits` table; set tokens live in host memory.
> - **Engine surface within `hekma-engine` 0.12.0** (no version bump): `RunEventKind` gains `LimitsChanged`, `RunError` gains `ScopeUnavailable`, `RaiseForbidden` and `VerbUnavailable`, `Case` gains `Rearm`, `CoverTag` gains `ReArm`, `LimitSource` gains `Caller` (a Caller's limit, applied only where tighter) (exhaustive public enums), and `RunLimits` gains `token_cumulative` and `dollar_cumulative_micros`, `RunEvent` gains `limits`/`prior_limits` (struct literals need the new fields). Additive: `Engine::stop_run`, `pause_run`, `resume_run`, `drain_run`, `plan_run_verb`, `select_run_summaries`, `set_run_limits`, `run_limits_view` (async and blocking), `LimitActor`, `RunLimitChange`, `RunLimitField`, `RunLimitsOutcome`, `RunLimitsView`, `LimitsDirection`, `RunLifecycleVerb`, `RunVerbError`, and the pure `governance::rearm` / `re_armed_keys`. The `run-ended` refusal's message now reads "has ended, so it cannot change".

> **Shipped in v0.12.0 — `hekma ps`: the Runs that need you, newest first (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`hekma ps`** lists the Runs that need attention: a Run is listed when it carries an Anomaly (an ended Run only within seven days of its end) or a `held`, `silent` or `stale` status; healthy open Runs are counted in the footer, not listed, and `--all` lists every Run inside that window. Rows are newest first and the footer prints the exact next-page command (the same view, Selector and `--limit` plus `--cursor`), which pages without duplicates; `--selector key=value,…` filters by label (bound or caller alike) in either view, and a listing pages past the 1000-Run cap the label verb keeps. Each row carries the CONTROL depth, the Run Status, the Anomalies with each latched Breach Action (`breach[block]` — a fenced agent never reads as merely healthy), the labels, the subtree usage and the headroom against the Run's **resolved** limits — naming the Policy that set them, with the cumulative token headroom on process-owning rows and no dollar figure where no Rate prices one. `--limit` defaults to 50, serves at most 1000, and `0` means the maximum. A read-only read: no host is started, nothing is created, an empty listing exits `0` with a note; `2` is an invalid selector, cursor or limit, `1` a store failure. `hekma agent list` keeps its own projection unchanged beside it.
> - **Control API.** `GET /v0/runs?selector=&view=exceptions|all&limit=&cursor=` (Operator bearer) serves the same document `hekma ps --json` prints — every filter, Selector and page parameter of the CLI has its equivalent — with typed `400`s (`invalid-selector`, `invalid-cursor`, `invalid-limit`, `invalid-view`); with no `limit` it serves the same 50-row first page as the CLI.
> - **Events.** `/v0/events` frames now carry `id: <seq>` (the event's position in the global outbox), accept `?selector=key=value[,…]` (only events whose subject Run currently carries the labels; events naming no Run are delivered only without a Selector; a filter read that fails is surfaced, never silent), and resume from `Last-Event-ID`: the server subscribes first, replays the outbox rows past the id through the active filter in bounded batches, then streams live with no duplicate and no gap at the seam (a replay batch that can no longer be read sends a `replay-error` frame and closes the stream). A seq below the retained floor answers `409 cursor-below-retention`, one past the tail `409 cursor-past-tail` — typed, never clamped.
> - **One-way upgrade.** The first open migrates `state.db` to schema 16 (three partial listing indexes). An older engine refuses the migrated state dir.
> - **Bench.** The perf harness gains `--ps-seed <N>`: seed N Runs (a documented status mix) into the state store and measure the listing's read-only open and first page plus counts; the `ps_first_page_p99_lt_1s` gate (strict) binds only on `--ps-seed` runs, and the default report stays byte-equivalent.
> - **Breaking engine surface within `hekma-engine` 0.12.0:** `RunError` gains `InvalidCursor` (exhaustive public enums). Additive: `Engine::list_runs` and `subscribe_sequenced` (async and blocking), the listing types (`ListRunsQuery`, `RunListing`, `RunListingDocument`, `RunSummary`, `RunBudgetView`, `ListingCounts`, `ListingView`, `LatchedBreach`), the cursor codec (`encode_cursor`, `decode_cursor`), `ended_run_cutoff`, `Engine::event_subject_labels`, and `format_rfc3339`/`now_unix_secs` re-exports.

> **Shipped in v0.12.0 — Policies and the `warn` default (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **The default Breach Action is now `warn`.** A breach with no Breach Action configured is recorded, raises the Run's `breach` Anomaly and is published, and acts on nothing. `pause`, `stop` and `block` stay opt-in.
> - **Upgrades keep your pause.** The first open of an upgraded state directory writes `budget.breach_action = "pause"` into the configuration of every agent that relied on the old implicit default, records one `breach_default_upgraded` event, and shows a "kept on pause by upgrade" note until a Breach Action is set explicitly. An agent whose configuration cannot be written still pauses. A malformed `breach_action` fails closed to `pause` with a diagnostic.
> - **Policies.** `hekma policy list|show|create|change|delete` (and `/v0/policies` on the Control API, Operator bearer) set Token Budgets, Cost Caps, a flat Rate and a Breach Action for every Run a `--selector` matches by **bound** label. Each limit resolves on its own: a malformed `breach_action` fails closed to `pause` before every other source (a Run's own action included, and without dropping the ceilings, the Rate or the model the agent set), then explicit limits on the Run or the agent, then the most specific matching Selector (a tie goes to the tightest value), then the stored `default` Policy. `--dry-run` reports the matched Runs and how many fall back to `warn` at their Control Depth. A named Policy arms a child Run's own level when its bound labels match; every Run resolves at creation, at every depth change and at every label change, so nothing waits for the first usage event. The Fleet's budget view names the Policies that supplied its limits (`policies`). An unknown `--clear` field, and a flat Rate on the `default` Policy (its model-keyed table is the only Rate it applies), are refused — exit 2 on the CLI, `422` for an unknown body field at every level of a PATCH and `400` for an unknown `clear` name.
> - **The `default` Policy** is stored and editable: no ceiling, `warn`, Scent-Check Mode `off`, and a model-keyed Rate table that starts empty (`hekma policy change default --rate-for <model> --rate-input … --rate-output …`). A Policy Cost Cap on a model with no Rate raises the `unpriced-model` Anomaly instead of staying silently inert.
> - **Changes apply at once.** A Policy change re-resolves every matched open Run: a ceiling lowered to or below usage breaches now, a raised one re-arms the latch and lifts the matching `block` fence reason on a live Run. Cumulative ceilings compare against the agent's lifetime totals; clearing a ceiling or deleting the Policy re-arms too, and a Selector change re-resolves the Runs both the old and the new Selector match.
> - **Fallback.** A Policy Breach Action a Run's Control Depth cannot execute acts as `warn` and raises the `depth-fallback` Anomaly.
> - **Events.** The bus, SSE and export carry two new event kinds, `policy` (created, changed, deleted — the payload names which under `change`, as the Run event does — with the matched and fallback counts) and `breach_default_upgraded`. The OTLP v1 export ignores them.
> - **One-way upgrade.** The first open migrates `state.db` to schema 15. An older engine refuses the migrated state dir.
> - **Breaking engine surface within `hekma-engine` 0.12.0:** `EngineEvent` gains `Policy` and `BreachDefaultUpgraded`, `Anomaly` gains `UnpricedModel` and `RunError` gains `PolicyNotFound` and `PolicyExists` (exhaustive public enums). Additive: `Engine::policies`, `policy`, `create_policy`, `change_policy`, `delete_policy` (async and blocking), `PolicyChange`, `PolicyOutcome`, `PolicyRecord`, `PolicyLimits`, `PolicyEvent`, `ScentCheckMode` and the resolution types.

> **Shipped in v0.12.0 — honest release diagnostics for a signal-killed paused agent (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **A signal-killed paused detached agent is no longer recorded as an adopted process when the engine releases it.** At shutdown the engine reconciles a paused detached agent that had already exited to `failed`; when that agent was spawned by this engine and died by a signal, the recorded cause now says "terminated by signal". Only an agent adopted from a previous engine — whose exit code this engine structurally cannot read — keeps the "exit code unavailable — adopted process is not this engine's child" wording. The `paused → failed` transition, the record settlement, and the coded-exit wording are unchanged.

> **Shipped in v0.12.0 — Control API body shapes.**
> Announced ahead of the release that shipped it:
>
> - **`start`, `stop` and `drain` bodies must be JSON objects.** A present body that is not the JSON object shape is refused `400 invalid_body` before anything runs, naming the expected shape: the bare sequence forms serde's derived reader used to accept (`[true]` a detached start, `[30]` a stop window, `[1500]` a drain bound) are refusals now. A body with a duplicate key (`{"timeout_ms":1,"timeout_ms":null}`) stays a `400 invalid_body`, as before — the derived visitor has always rejected repeated keys; only the sequence forms change behaviour. A truly absent body still means each verb's own default — the manifest drain tier or the engine's stop window.

> **Shipped in v0.12.0 — bound labels: `hekma label` (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`hekma label set|remove`** binds and unbinds labels on one Run (by run id), on an agent's open Run (by name), or on every open Run a `--selector key=value[,key=value…]` matches, bound or caller labels alike. Several matches are listed and confirmed (`--yes` skips the question; without a terminal the command is refused unless `--yes` is given, so scripts never hang), `--dry-run` shows each Run's planned change and writes nothing, and `--json` prints one result per Run. A refusal on one Run does not stop the others; the exit code is the first failure's (`3`, `4` or `2`). No match exits `0` with a note; more than 1000 matches is refused.
> - **Precedence.** A label set with the verb is bound with origin `label-verb` and, per key, outranks the agent's `labels.<key>` configuration (origin `config`) and any caller label; a later configuration write, a crash relaunch or an adoption keeps it. Removing it restores the configured value in the same change. Removing a configured label (`label-from-config`, naming the key to change) or a caller label (`label-not-bound`) is refused, as is any change to an ended Run (`run-ended`). Labels belong to the Run: a new `start` opens a Run without them.
> - **A Caller cannot set a bound key.** A caller label on a key already bound on the Run is refused (`label-bound`), and the store never turns a bound label into a caller label.
> - **Control API.** `GET /v0/runs/{id}/labels` and `PATCH /v0/runs/{id}/labels` (`{"set": {…}, "remove": […], "dry_run": bool}` → the labels after, the labels before, `changed`), Operator bearer only; refusals carry the codes above as `409`, an unknown agent target is `404 instance-not-found`, a malformed change is `400 invalid_body`, and an unknown body field is refused so a misspelled `dry_run` never writes.
> - **Events.** A `labels-changed` Run event gains `prior_labels` (the bound labels before) and a cause (`label-verb` or `config`); every bound label on every surface gains `origin`. Additive; the Run event schema stays 1.
> - **One-way upgrade.** The first open migrates `state.db` to schema 14, recording `config` as the origin of every bound label.
> - **Engine surface (within 0.12.0):** `Engine::label_run`, `select_runs` and `instance_run` (async and blocking), `LabelChange`, `LabelOutcome`, `LabelOrigin`, `Selector`, `SelectorScope` and `MAX_SELECTED_RUNS`; `Label` gains `origin`, `RunEvent` gains `prior_labels`, and `RunError` gains `RunEnded`, `LabelFromConfig`, `LabelNotBound`, `LabelBound` and `TooManyRuns`.

> **Shipped in v0.12.0 — Runs as first-class entities (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **Per-run budgets no longer reset when a crashed agent is relaunched.** A Restart Policy relaunch now continues the same Run: the run id is kept, per-run Token Budgets and Cost Caps keep counting from before the crash, a breach already recorded for the Run does not fire again, a `pause` or `stop` it already fired is applied again to the relaunched agent, and a per-run `block` fence is up again before the relaunched agent's first call. Only `start` opens a new Run. If you relied on a crash resetting a per-run budget, raise the ceiling or stop and start the agent.
> - **Every supervised start is a Run.** Starting an agent creates a Run with a ULID run id (`run_01JZ6Q9G3S8V2X7K4M1N5P0R2T`); ids recorded before (`run-…`) stay valid. A Run carries a Control Depth (`supervised`, or `supervised (no wire)` for a `self-reported` agent), a Run Status (`active`, `held`, `ended`) that follows the agent's lifecycle, and Anomalies: `failed` while a crashed agent awaits its relaunch (kept if the Restart Policy gives up) and `breach` once a Token Budget or Cost Cap breaches, whatever the Breach Action.
> - **Child Runs.** `hekma run open --parent <agent|run-id>`, `hekma run close` and `hekma run show` (and `POST /v0/runs`, `GET /v0/runs/{id}`, `POST /v0/runs/{id}/close` on the Control API, `Engine::open_child_run`, `close_run` and `run` for embedders) let a Host open a child Run for one unit of its own work. A child's usage counts on every ancestor and every ancestor's ceilings apply; its own per-run ceilings take `warn` (`pause`, `stop` and `block` are refused for a child Run for now). Pausing or stopping the agent holds or ends its child Runs, each recording the cause. Runs nest at most 8 levels. Run refusals carry a stable `error.code` on the Control API and documented exit codes on the CLI.
> - **Labels from configuration.** `hekma agent config set <agent> labels.<key> <value>` binds a label on the agent's Runs (merged per key across layers, applied at once to a running agent, never delivered to the agent).
> - **Run events.** The event bus, `/v0/events` and the export carry a new `run` event kind (created, depth changed, status changed, Anomalies changed, labels changed, ended), published right after the event that caused it — a breach is followed by the Run's `breach` Anomaly, a transition by its Run's status change. OTLP metrics are unchanged.
> - **Governance vectors 1.1.0 → 1.2.0 (additive):** a tenth rule tag `ancestor-ceilings` and a new `chain` case kind (5 cases) appended after the unchanged 1.1.0 set, for 39 in all; `provenance.generated_from` gains `governance::decide_chain`; new checksum.
> - **One-way upgrade.** The first open migrates `state.db` to schema 13: the live Run of each running agent keeps its id, every other recorded run id becomes an ended Run, and breach latches now reference their Run. An older engine refuses the migrated state dir.
> - **Breaking engine surface — `hekma-engine` → 0.12.0, a one-hop jump on crates.io (0.7.0 → 0.12.0; the intermediate 0.8.0–0.11.0 bumps were in-tree version reservations only, never published — everything they announced ships in 0.12.0):** `EngineEvent` gains `Run`, the governance `Case` gains `Chain` and `CoverTag` gains `AncestorCeilings` (exhaustive public enums), and `RunId::mint` returns the ULID shape. Additive: the Run model (`RunRecord`, `RunView`, `RunEvent`, `RunError`, `ControlDepth`, `RunStatus`, `Anomaly`, `Label`, `ChildRunRequest`, the verb × Control Depth table `verb_cell`), `decide_chain`, `ChainCase` and `parse_dollars_to_micros`.

> **Shipped in v0.12.0 — one data-path owner: the CLI routes through a local Service Host.**
> Announced ahead of the release that shipped it:
>
> - **Every `hekma agent` write goes through the Service Host** that owns the state directory: `register`, `remove`, `start`, `stop`, `pause`, `resume`, `drain`, `send`, `config set` and `memory attach|detach` are each one Control API call. When no host serves the directory, the first write starts one in the background (`hekma serve --autostart`, output in `<state-dir>/serve.log`) and waits up to 10 s for it; concurrent commands share it. Reads (`list`, `show`, `usage`, `logs`, `config get`) open `state.db` read-only and never start a host — on a fresh machine `hekma agent list` creates nothing.
> - **Agents outlive the terminal.** A plain `hekma agent start` keeps the agent running — supervised, metered and within its budget — after the command and its terminal exit; the stderr note names the host's pid and `hekma agent stop`. `send` now reaches an agent a separate `start` command started. `--detach` still disarms the handle, so the agent also survives the host's exit; its note is reworded to match. An `engine-observed` detached start is still refused (exit 5).
> - **The background host leaves on its own:** it ignores SIGHUP, and drains and exits once no agent is live and no command reached it for 30 s, or when its state directory is deleted. It passes the starting command's environment to its agents, as the CLI's own engine did (restart it to pick up a changed environment); an explicit `hekma serve` keeps the child-environment allowlist and never idle-exits.
> - **Reads never write, and say so when the record is behind.** When `list` or `show` finds a `running` or `paused` instance whose process is gone (its host and the agent were killed, or the machine went down), it shows `failed`, with the cause naming the pid, and keeps the stored state in the additive `recorded_state` field, with a stderr note; the next write's host records the change.
> - **Same messages, same exit codes.** The Control API carries the engine's typed error (the additive `error.engine_error` object), which the CLI renders exactly as before; the engine's notes raised during a write ride back to the command's stderr. A host that cannot be found or started is exit 1, naming `serve.log`. `stop --timeout` is served within `1..=86400` s (`0` becomes a 1 s window, with a note).
> - **Every serve binds a loopback local endpoint** (127.0.0.1, an OS-chosen port, a fresh 256-bit token) recorded in an owner-only `<state-dir>/control.json`, removed at shutdown, with a new `local control endpoint on …` notice. `--listen` adds the operator's listener beside it.
> - **Breaking: a non-loopback `--listen` requires TLS.** `hekma serve --listen 0.0.0.0:8477 …` without `--tls-cert` and `--tls-key` (PEM) is refused with exit 2 before anything binds or opens (it used to serve plain HTTP with a warning). With both, the listener answers HTTPS only (the vendored rustls + ring stack). The `hekma-host` binary takes the same flags; the container recipe in the hosting docs is updated.
> - **Auth goes through one credential resolver:** SHA-256 hashes with a class and a class × surface authority matrix replace the single bearer compare. The local token and the `--bearer-secret` value are both operator bearers and work on both listeners; the reserved `403 forbidden` answers a credential class a surface does not allow.
> - **New Control API routes:** `POST /v0/instances/{name}/send`, `PUT`/`DELETE /v0/instances/{name}/memory`, `PUT /v0/instances/{name}/restart-policy`; `DELETE /v0/instances/{name}` takes `?disposition=retain|delete&force=true|false`; `POST …/start` takes an optional `{"detach": true}`.
> - **`hekma-engine` (additive):** `Engine::open_read_only` (a `query_only` connection, a closed writer, no adoption, no reaper; a missing `state.db` reads as an empty fleet), `Registry::open_read_only`, `Registry::resolve_state_paths`, and `StoreError::NeedsMigration` (a read-only open of an older schema). `StoreError` is an exhaustive public enum, so an exhaustive downstream `match` needs an arm.

> **Shipped in v0.12.0 — one store writer and Run-scale storage (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **One writer per engine process.** Every `state.db` write now runs on one store writer thread with its own connection; the registry's connection is read-only. A write waits at most 1 s to be taken, then fails with the typed `Busy` error (`waited_ms: 1000`, was up to 5000) and is not applied, so a retry is safe; metering retries it without ever skipping usage. Two engine processes on one state dir still serialize through SQLite's write lock.
> - **One transaction per event.** A usage event, its per-instance and per-Run rollups, the budget evaluation, every breach it fires and their outbox entries commit together; a transition commits its state, event row and outbox entry together. Usage totals and the budget evaluation read the rollups instead of re-summing the ledger.
> - **Event order on a breach changes:** the bus and the export now show usage, then every breach it fired, then the `pause`/`stop` transition (was usage, token breach, pause, dollar breach). Bus order still equals commit order.
> - **Breaches re-fire once when the Breach Action changes mid-Run.** The latch that stops a breach repeating is durable and keyed by action, so changing `budget.breach_action` after a breach fires it once more under the new action — live, as adoption already did. Switching to `block` after a breach now records a `block` breach, so the fence survives an engine restart.
> - **The records move into `state.db`.** Transitions, breaches and the export outbox are tables; `instance.log` and `breaches.log` are still written after each commit as mirrors. `resync_events`, `transition_events`, `budget_breach_events` and the export read the database; `torn_tail_skipped` and `blank_lines_skipped` stay on the wire and are always `false`/`0`. An outbox write failure now fails the event's commit (it used to be best-effort). Removing an instance removes its event rows.
> - **Export seqs are global.** One sequence in the database orders every engine process sharing the state dir (was one counter per process).
> - **Adopted observed instances no longer lose usage.** Usage rows carry a launch generation bumped at every spawn, restart and adoption, so the metering listener's sequence restarting after an adoption is no longer dropped as a replay.
> - **One-way upgrade — stop older engines first.** The first open migrates `state.db` to schema 12 and imports `instance.log`, `breaches.log`, `outbox.jsonl` and `outbox-ack.json` once (seqs and the ack carry over; the outbox files are renamed `*.migrated`; unreadable log lines are named on the engine log). An older engine refuses the upgraded state dir as too new when it opens it, but one already running (a `hekma serve`) does not notice: stop it before upgrading. Usage it still records is counted, but its transitions, breaches and export entries after the upgrade are not.
> - **`hekma-engine` → 0.12.0** (the in-tree 0.11.0 step; crates.io sees one hop from 0.7.0) for the schema step and the changed event order and outbox contract. No public types change.

> **Shipped in v0.12.0 — `hekma agent show`, `usage <name>` and `config get` tables no longer clip a header, or a value the table has room for.**
> Announced ahead of the release that shipped it:
>
> - The human tables capped their columns in code, not from the terminal: `hekma agent show` printed its Capabilities header as `Support (curren…` and capped every Runtime-status value at 48 columns however wide the terminal was — a Usage row carrying both scopes lost its current-run figures (`this run: in …`), and a tokens-plus-dollars Budget row lost its inline estimate label to `(estimat…`. A column's cap is now never below its header's width, so a header renders whole wherever the table fits, and the Value columns of `show`, `usage <name>` and `config get` grow with the terminal up to their longest cell, taking only the width the table's other columns leave (a long `config get` value never squeezes the Validated and Source columns). The width comes from `COLUMNS`, else the terminal's width, else 80 columns when stdout is not a terminal (79 on Windows), clamped to 40–132 columns. A row the table has no room for is still cut at the width with `…` — on 80 columns that can fall inside a dollar label — while `--json` carries every figure whole. `hekma agent list` keeps its compact 80-column design; `--json` output and exit codes are unchanged.

> **Shipped in v0.12.0 — the wire fence: a `block` Breach Action (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`budget.breach_action = block`** (never a default): on a budget or Cost Cap breach the engine-observed metering listener refuses every further model call. The agent process keeps running (no lifecycle transition); the breach event records `"action": "block"` and the engine log notes the fence. `GET`/`HEAD`/`OPTIONS` requests still pass.
> - **The refusal is the first slice of `proxy-wire v1`:** HTTP `402`, `content-type: application/json`, `x-should-retry: false`, no `retry-after`, and a body that parses as an OpenAI and an Anthropic error — `{"type":"error","error":{"type":"hekma_budget_block","code":"<tokens|dollars>_<per_run|cumulative>","message":…,"param":null,"dimension":…,"scope":…,"proxy_wire":"v1"}}`. No limit, total, instance name or request/response content. Later releases keep it unchanged.
> - **When it lifts:** with the Run. A new Run that starts at or over a `block` ceiling is fenced before its process spawns; an engine restart or adoption on the same `--metering-listen` port rebuilds the fence from the breach log. A Restart Policy relaunch starts a new Run with a fresh per-run budget (the engine log says so when the replaced Run was fenced). Un-fencing a live Run on a raised ceiling is planned for a later release.
> - **Refused where it cannot work:** `config set … budget.breach_action block` fails on an instance without the listener (a `self-reported` source), naming the source. If `block` reaches such an instance another way, the breach records, acts as `warn`, and the engine log says so.
> - **Cooperative:** the fence refuses calls routed through the listener; an agent calling its provider directly is not fenced.
> - **Governance vectors 1.0.0 → 1.1.0 (additive):** a ninth rule tag `block-fence`, three `block` decision cases and a new `fence` case kind (5 cases) appended after the unchanged 1.0.0 set (26 cases), for 34 in all; `provenance.generated_from` gains `governance::fence_refusal`; new checksum.
> - **Breaking engine surface — `hekma-engine` → 0.12.0 (the in-tree 0.10.0 step; crates.io sees one hop from 0.7.0):** `BreachAction` (an exhaustive public enum) gains `Block`, so an exhaustive downstream `match` needs an arm. Additive alongside it: `fence_refusal`, `fence_code`, `FenceRefusal`, `FenceCase`, `Case::Fence`, `CoverTag::BlockFence`, and the `FENCE_*`/`PROXY_WIRE_VERSION` constants. The OTLP `hekma.budget.action` attribute gains the `block` value.

> **Shipped in v0.12.0 — Hekma's identity: the control plane for agent workloads (docs + metadata).**
> Announced ahead of the release that shipped it:
>
> - The README, the docs index, the `hekma --help` line, the `hekma` crate description and the Homebrew formula description now introduce Hekma as the control plane for agent workloads: one way to run, see and steer any agent. Budgets become one control among several rather than the headline.
> - Four docs pages describe what is being built, each tagged with its stage: [Runs](docs/runs.md) and [Policies and the warn default](docs/policies.md) (*in development*), [Run Keys](docs/run-keys.md) and [Attach and wire control](docs/attach.md) (*planned*). Nothing on them ships in this change; names, commands and defaults may change before they do.
> - No behaviour changes: the default breach action is still `pause`. Its coming change to `warn` will be announced in its own release notes, and agents that rely on today's default keep `pause`.

> **Shipped in v0.12.0 — the agents-in-CI recipe (docs + dogfood lane).**
> Announced ahead of the release that shipped it:
>
> - A recipe page (docs/agents-in-ci.md) ships the whole copy-paste path: a tag-pinned checksum-verified binary download, agent registration with a token budget and Breach Action, two-clock bounding (`timeout-minutes` + Hekma's bounded commands), a `$GITHUB_STEP_SUMMARY` renderer over `--json` (micro-dollars with their `estimate_label`, honest `—` where no rate or cached subset exists), exit-code branching with the no-breach-code honesty (a breach is proven from the Fleet row, spend from usage totals), and `secret:NAME` wiring for auth-gated agents. A new `agents-in-ci` CI job dogfoods the recipe on every PR with two deterministic legs against the bundled fake agent — a success leg that asserts the committed batch, the budget block, and the exact derived dollars (1650 µ$ estimated), and a breach leg that proves the 90-token pause from the public surface and asserts the honest absence of dollar fields when no rate is configured.

> **Shipped in v0.12.0 — the adapter gallery (docs surface).**
> Announced ahead of the release that shipped it:
>
> - A curated, CI-validated index of the agents that run under Hekma ships under `docs/adapters/`: ten entries — Copilot CLI, Hermes, opencode, Claude Code, Codex, Gemini CLI, goose, Crush, Aider, Cursor CLI — each with a per-capability honesty table in the Capability Declaration vocabulary, an explicit evidence class (`run-verified` / `contract-validated` / `characterized`), and the re-validation duty. The Aider entry ships the gallery's first `adapter.toml`, validated on every push by the conformance kit against a PATH-shadowed bundled fake (CI never launches real agents); drift guards fail the build when a manifest, its page, or any of the three nav surfaces diverge. The README and the docs site link the gallery; the deployed-site port is live (the docs probe pins the gallery URL).

> **Shipped in v0.12.0 — opt-in OTLP telemetry export (the `otlp-metrics v1` exposition).**
> Announced ahead of the release that shipped it:
>
> - `hekma serve` (and the `hekma-host` container binary) gains three flags — `--otlp-endpoint <url>`, `--otlp-headers <k=v,...>`, `--otlp-flush-interval <secs>` (default 10) — that turn on a host-owned metrics exporter: it subscribes read-only to the engine's committed-event stream and POSTs OTLP/HTTP+JSON metric batches to `<endpoint>/v1/metrics` on a bounded cadence. The privacy default is structural: with no endpoint configured the exporter does not exist — no task, no dial, nothing leaves the machine (test-proven). The exposition is versioned and documented in docs/telemetry.md: `gen_ai.client.token_usage` (histogram, `gen_ai.token.type` input/output/cached, fixed documented bounds; `gen_ai.client.operation_duration` is absent — no producer, never fabricated), `hekma.budget.breaches` (sum, dimension/scope/action attributes), `hekma.usage.cost` (cumulative USD sum from integer micro-dollars, MANDATORY `estimate_state` attribute — a reconciled figure is a new series, never a replacement; no code path exports an unlabeled dollar), `hekma.agent.state` (gauge by state), and `hekma.otlp.dropped` (the always-emitted self-metric for bus lag, queue overflow, and dropped batches — every loss is also a `[hekma] ` stderr diagnostic). Wire rules follow the opentelemetry-proto JSON mapping (camelCase, decimal-string 64-bit ints, numeric `aggregationTemporality`); resource attributes carry `service.name=hekma-host`, the version, and a state-dir-derived instance id. Delivery degrades visibly and never blocks supervision: bounded POST timeouts, bounded retries for 429/503/504 and timeouts only, drop-oldest under a collector outage, and a bounded final flush at shutdown whose undelivered in-flight points are named (cumulative sums reset at restart — the documented restart-reset; the outbox remains the only durable export surface). the collector may be `http://` or `https://` (`--otlp-ca-file` adds a root to trust; see the `otlp-metrics v2` entry); header values may be `secret:NAME` references resolved at startup (unresolvable = a typed startup refusal; values live behind a redacting type and never enter a log). Two honest v1 limitations: `hekma.usage.cost` data points come only from cumulative-scope dollar breaches (an instance that never breaches exports no cost series; per-usage-event cost needs a named engine payload extension), and the exporter observes only its own lifetime (adoption-time events before exporter start and the shutdown-drain window are not exported — by design; the ledger stays lossless). **No engine API changes, no new event kinds, no new dependencies** — the host's dependency tree is unchanged; the exporter is unpublished-crate surface (`hekma-host`, `publish = false`).

> **Shipped in v0.12.0 — the service-mode gateway reference manifest and the four TCK sections (conformance kit + docs).**
> Announced ahead of the release that shipped it:
>
> - **The reference gateway manifest** (`hekma-conformance`, path-only crate — no crates.io bump): `gateway_manifest_text`/`write_gateway_manifest`/`free_loopback_port` plus the `GATEWAY_*` constants compose THE one manifest that declares all five epic-18 service-mode declarations — `[readiness]` http-get on the models endpoint, `[liveness.heartbeat_file]`, `[exit_codes] restart_requested = [75]`, the `[lifecycle.pause]`/`[lifecycle.resume]` sentinel pair, and `[drain]` (`timeout_ms` + `idle_file`) — alongside the two delivery pairs (`[config.model]`, the reserved `memory.dir`) and the `--dump` seam the config/memory proofs read, all carried by ONE composed start command (each fixture flag arms its own thread; composition over construction). `docs/manifest.md`'s Complete Example shows the same shape — the kit's reference IS the docs' example.
> - **Four new TCK sections — `drain`, `readiness`, `liveness`, `exit_classes`**: the conformance report grows from eight to twelve sections in a FIXED pipeline order (drain deliberately BEFORE pause: the drain's pause command is what first writes the subject's pause sentinel, and an idle signal anchored on its first appearance cannot predate the drain). Each section consults the subject's DECLARATION: declared → the behavior is proven end-to-end (every failing leg runs on a TWIN with its own declaring manifest — a subject is never deliberately broken or exited); undeclared → `not_applicable` naming the absence; a declaration that cannot be re-read → the section FAILS naming the cause (never a fabricated "declares nothing"). Native builtins declare none of the manifest service sections and read the honest absences.
> - **The pause section's dispatch awareness**: a declared pause/resume COMMAND pair is DEMONSTRATED (the `pause-cooperative`/`resume-cooperative` causes naming the rendered commands) on every OS and capability level — `unsupported` included — mirroring the engine's cooperative-first dispatch; a Guaranteed level still proves the real-suspension seam on the TCK's own signal-path probe.
> - **The hermes successor has landed** (the AD-19 wait is satisfied): the deprecation surfaces ([adapter contract](docs/adapter-contract.md#deprecation-policy), `docs/commands.md`, `docs/agents.md`) now record that a gateway-shaped agent registers as a manifest adapter declaring the five service-mode sections — the shape the kit proves end-to-end. The `hermes` kind keeps working unchanged; removal stays at a future MAJOR per the ratified policy. No hermes code changed.
> - **No version bumps, no engine behavior changes**: the Adapter Contract stays **1.1.0**, `hekma-adapter-api` stays **0.3.0**, `hekma-engine` stays at its in-tree **0.9.0** (it ships as 0.12.0), and the report's `schema_version` stays `1` — the growth is additive surface on the conformance kit alone. Consumers pinning the report's section list need the new count (12) and order.

> **Shipped in v0.12.0 — cooperative pause commands and the drain verb.**
> Announced ahead of the release that shipped it:
>
> - **The optional `[lifecycle.pause]`/`[lifecycle.resume]` command pair and the `[drain]` section** (Adapter Contract stays **1.1.0**, additive same-major): a manifest may declare pause/resume as op templates the ENGINE runs — the agent suspends and resumes itself under its own program (exit 0 within the engine's 30 s standalone command cap), OS-independent by construction, and working even where the capability table says `unsupported`. The templates form a PAIR: exactly one of the two is refused at registration with both fields named (a cooperative pause the adapter cannot reverse would strand the instance paused forever). The optional `[drain]` section declares the drain verb's bounded wait: `timeout_ms` (`1..=600000`, required) and an optional Agent-Home-relative `idle_file` the engine polls for freshness (absent ≡ stale) — the stop-new-work → bounded-wait → stop composite. A contract-1.0.0 engine rejects `[drain]` at parse time, naming it (the older-same-major-engine rule, for free). Registration validation also refuses control characters in the pair's `exec`/`args` (they can only ever render into recorded causes — never executed blind) and a `Component::Prefix`-shaped `idle_file`.
> - **The cooperative-first dispatch**: when the command pair is declared, `pause`/`resume` RUN THE COMMANDS instead of dispatching the OS signal path, and the stop of a cooperatively-paused instance SKIPS the OS resume signal (there is no suspension to undo) with a visible note saying so. A command that exits nonzero or cannot spawn REJECTS the verb with the durable state untouched (`PauseCommandFailed` — never a fake pause; the command's captured stderr tail rides the failure detail), and a command stuck past the 30 s standalone cap is killed and rejected the same way — the kill's reap is BOUNDED, so an unkillable corpse is named honestly rather than hanging the verb. The RESUME direction is PAUSE-KIND-GATED: only a COOPERATIVE pause runs the declared resume command — a `resume` of a signal-frozen (operator- or breach-paused) instance stays on the SIGCONT path even with the pair declared (a command edge there would record `running` over a still-frozen process). The transitions record the NEW `pause-cooperative`/`resume-cooperative` causes naming the rendered command (the environment is never rendered — no-leak). One deliberate exception: a budget-breach pause keeps the REAL signal suspension (enforcement needs a process the engine actually froze), and manifests WITHOUT the pair behave byte-identically to before (pinned by test, signal path intact).
> - **The new `drain` verb** (`hekma agent drain <name> [--timeout-ms <ms>]`): runs the declared pause command, waits — BOUNDED — for the declared idle signal, then stops through the ordinary ladder. The bound is three-tier (`--timeout-ms` > `[drain].timeout_ms` > the 30 s engine default) and governs the pause command too. An OVERRUN inside a drain is the timed-out path, not a rejection: the killed command commits NO `pause-cooperative` edge (the row stays `running` — the bound, not the adapter, ended it) and the drain proceeds to its unconditional stop with the honest `completed: false` — unlike the standalone `pause`, which rejects on the same overrun. The wait watches the AGENT too: a child that ends on its own mid-wait (a crash or a declared exit) breaks the wait early with a diagnostic, and the outcome is honestly not-completed — never a fabricated completion. BOTH outcomes are command successes (exit 0): a drain that outlives its bound STILL stops the instance — the last step is unconditional — and reports the honest `completed: false` on the terminal `drain-stopped` cause (with the measured `waited_ms`), noted on stderr rather than errored. A manifest with neither commands nor a `[drain]` section has no declared wait: the drain stops directly, reports a zero wait, and says so with a diagnostic. Refusals: the instance must be `running` (`DrainRefused`, exit 4 for a non-running row), and a `--timeout-ms` outside `1..=600000` is a usage error (exit 2).
> - **New additive surfaces**: `hekma-adapter-api` rides **0.3.0** (`CONTRACT_VERSION` stays 1.1.0 — the `Drain`/`DrainSpec` types join the exit-code types this release; the pair rule lives in registration validation); `hekma-engine` unchanged at its in-tree 0.9.0 (it ships as 0.12.0), BUT the public `TransitionCause` enum gains the `PauseCooperative { command }`, `ResumeCooperative { command }`, and `DrainStopped { completed, waited_ms }` arms — **hosts matching `TransitionCause` exhaustively need the new arms** — the public `EngineError` enum gains `PauseCommandFailed { name, direction, command, detail }`, `DrainRefused { name, state }`, and `DrainBoundInvalid { bound_ms }` — **hosts matching `EngineError` exhaustively need the new arms** — and `EngineOptions` gains one `#[doc(hidden)]` field (`pause_command_cap_override`, the command cap's test-scaling seam) — **hosts constructing `EngineOptions` exhaustively (without `..Default::default()`) need that field**. New public API: `Engine::drain`/`Blocking::drain` returning `DrainReport { instance, outcome }` with the `DrainOutcome { completed, waited_ms }` record. **Reader break, beyond the compile-time arms**: the `pause-cooperative`, `resume-cooperative`, and `drain-stopped` SERDE tags are new on the wire — an older binary deserializing a newer engine's event stream or `--json` output containing such a transition fails with an unknown-variant error. The Control API gains `POST /v0/instances/{name}/drain` (optional `{"timeout_ms": N}` body, `1..=600000`; both outcomes are `200` — the `DrainDocument` reports `completed: false` honestly rather than as an error), and a `PauseCommandFailed` maps to **409 Conflict** there and on the lifecycle routes (the adapter refused the verb and the state is untouched — a retryable conflict, never a 500), joining `DrainRefused` in the conflict class. No new lifecycle states, no new exit codes.

> **Shipped in v0.12.0 — declared exit-code classes and the stable-window reset.**
> Announced ahead of the release that shipped it:
>
> - **The optional `[exit_codes]` manifest section** (Adapter Contract stays **1.1.0** — a third additive section in the same minor as `[readiness]`/`[liveness]`): two optional lists giving the agent's OWN exit codes declared meaning — `restart_requested = [75]` (the conventional "please relaunch me" ask) and `clean = [0]` (finished on purpose). With no section, every unrequested exit remains a crash — byte-identical **for a young run** (pinned by test); the stable-window reset below is engine-owned and UNCONDITIONAL, so a no-section run that crashed after ≥ 30 s of stable running resets the counter exactly as a declaring one does. Validation enforces the portable exit-code domain (`0..=255` — unix exit status carries the low 8 bits, so a wider Windows code above 255 could never be observed there; declare the portable form), list disjointness (a code in BOTH lists is refused at registration naming both fields), and no duplicates within one list (the resolver's own validation check — `deny_unknown_fields` protects the section's field names throughout). A contract-1.0.0 engine rejects the section at parse time, naming it (the older-same-major-engine rule, for free).
> - **The two classes' semantics**: a declared `restart_requested` code takes the ordinary crash-path dance — `running → failed` under the NEW `restart-requested` cause naming the declared class, a restart plan on the standard backoff — but the consecutive-failure counter is **NOT charged**: the agent's own recycle proves neither stability nor failure. A restart-requested loop therefore NEVER trips the crash-loop terminal (the operator declared the code a relaunch ask — punishing it would punish exactly the blessed behavior) while the backoff still grows with the recycle streak to its 60 s cap, so the RATE is bounded even though the terminal is unreachable. Under `Restart Policy: never` the operator's policy outranks the adapter's ask: terminal `failed`, no restart, cause intact. A declared `clean` code lands `stopped` under the NEW `clean-exit` cause — settled exactly like a requested stop, no restart, no counter action; the operator's next fresh start is the counter reset, as it has always been. The classes classify RUNS, not launches: an exit during `starting` (survival window, readiness probe, ACP handshake) is a launch failure and is never classified, and a signal exit carries no code to classify.
> - **The stable-window reset (engine-owned, not adapter surface)**: the engine tracks how long a run has held `running` continuously; a crash after ≥ 30 s of stable running resets the consecutive-failure counter FIRST, so the crash charges as failure #1 (the reset is named in the cause's detail: "the previous run was stable for Ns — consecutive-failure count reset"). A pause interval never counts — the anchor restamps at every resume, so a 10-minute pause followed by a 1-second crash reads as exactly that (the process served nothing while paused). An adopted instance's anchor starts at ADOPTION: pre-adoption run time is unobservable, so its crash resets only after the adopting engine itself watched the whole window. The window is engine supervision policy at a fixed 30 s — deliberately not a manifest knob (the 18-1 engine-owned-cadence precedent).
> - **New additive surfaces**: `hekma-adapter-api` rides **0.3.0** (`CONTRACT_VERSION` stays 1.1.0 — the `ExitCodes` type joins the readiness/liveness types this release); `hekma-engine` unchanged at its in-tree 0.9.0 (it ships as 0.12.0), BUT the public `TransitionCause` enum gains the `RestartRequested { code, detail }` and `CleanExit { code }` arms — **hosts matching `TransitionCause` exhaustively need the new arms** — and the `EngineOptions` struct gains one `#[doc(hidden)]` field (`stable_run_window_override`, the engine's own test-scaling seam for the window) — **hosts constructing `EngineOptions` exhaustively (without `..Default::default()`) need that field**; it is not an operator surface. **Reader break, beyond the compile-time arms**: the `restart-requested` and `clean-exit` SERDE tags are new on the wire — an older binary deserializing a newer engine's event stream or `--json` output containing such a transition fails with an unknown-variant error. No new CLI verbs, no new exit codes: `show`/`fleet` name the class and code through the existing failed-cause projection, and the stable-reset detail rides it too.

> **Shipped in v0.12.0 — declared liveness: the unresponsive failure.**
> Announced ahead of the release that shipped it:
>
> - **The optional `[liveness]` manifest section** (Adapter Contract **1.1.0**, additive same-major — the `[readiness]` section's sibling, same release): ONE declared check, `[liveness.heartbeat_file]` (an Agent-Home-relative file the agent rewrites to prove it is alive) or `[liveness.http_get]` (the same loopback-literal `http://` URL family the readiness probe enforces, plus the one expected status), each carrying `max_age_ms` (`250..=600000`; the floor keeps every declared window at least one reaper tick wide — nothing sub-observable). Validation enforces exactly-one-sub-table and the per-kind value rules, reusing the readiness URL validator so the two sections cannot drift (`deny_unknown_fields` typo protection throughout). A manifest without the section behaves exactly as before — process liveness only; the reaper's transition-EVENT sequence is byte-identical across passes and pinned by test (the pass additionally runs phase-4 snapshot bookkeeping, behaviorally invisible and covered by the same pin). A contract-1.0.0 engine rejects the section at parse time, naming it (the older-same-major-engine rule, for free).
> - **ONE unifying semantic**: the declared signal failing **continuously** for `max_age_ms` fails the instance (`running → failed`, cause `unresponsive`, naming the check and its failing streak). The window is enforced, never observed: a missing heartbeat file is failing from the start (absent ≡ stale), a blip that recovers inside the window never fails, and the engine surfaces the window edges ONCE each — a first-failure diagnostic when the window opens and a recovery diagnostic if the signal returns — never per-tick spam (a signal that flaps repeatedly gets three such pairs, then ONE suppression note, while the window keeps working). A **paused** instance is never probed (a suspended process cannot heartbeat; a pause can never fail the agent), and the window lives in supervision: a restart, an adoption, or a resume-after-pause re-derives it fresh (an adopted instance may honestly get up to one extra window of grace; between commands a detached instance is not evaluated at all — the command-scoped supervision honesty).
> - **The Restart Policy applies verbatim**: an unresponsive failure is a crash for the policy's purposes — restarts ride the normal backoff, and five consecutive unresponsive failures land the ordinary crash-loop terminal (the terminal verdict rides the reaper's ONE diagnostic AND the cause itself — whose optional `detail` carries any expiry honesty, so `show`'s failed-cause projection renders it too). This is the deliberate contrast with the readiness gate, which is terminal by design: a readiness timeout replays a broken deployment, while a liveness failure names an agent that demonstrably launched and then stopped proving it is alive.
> - **New additive surfaces**: `hekma-adapter-api` → **0.3.0** (`CONTRACT_VERSION` stays 1.1.0 — the `Liveness`/`HeartbeatFileCheck`/`HttpGetCheck`/`LivenessCheck` types join the readiness types this release); `hekma-engine` unchanged at its in-tree 0.9.0 (it ships as 0.12.0), BUT the public `TransitionCause` enum gains the `Unresponsive { check, failing_for_ms, detail }` arm — **hosts matching `TransitionCause` exhaustively need the new arm** (the same rule the `ReadinessTimeout` arm announced). `detail` is OPTIONAL (`Option<String>`, `skip_serializing_if` — absent on the wire when there is nothing to say; populated today only by the liveness expiry's onset honesty, e.g. a heartbeat file that was ALREADY stale when the window first observed it). **Reader break, beyond the compile-time arm**: the `unresponsive` SERDE tag is new on the wire — an older binary deserializing a newer engine's event stream or `--json` output containing an unresponsive transition fails with an unknown-variant error. No new CLI verbs, no new exit codes: `show` names the check + the failing streak through the existing failed-cause projection, `fleet` carries it, and the window diagnostics ride the engine's stderr surface.

> **Shipped in v0.12.0 — readiness probes: the adapter-declared gate on `starting → running`.**
> Announced ahead of the release that shipped it:
>
> - **The optional `[readiness]` manifest section** (Adapter Contract **1.0.0 → 1.1.0**, additive same-major — joined in the same release by the `[liveness]` section, the block above): ONE declared probe — `http-get` (an `http://` URL + expected status), `file-fresh` (a file's maximum modification age, relative to the Agent Home), or `log-contains` (a substring in this Run's captured agent output) — with its own `timeout_ms` budget (`1..=600000`). Validation enforces the per-kind value rules and rejects another kind's fields (`deny_unknown_fields` typo protection). A manifest without the section behaves exactly as before — the pre-1.1.0 start sequence is byte-identical, pinned by test. An engine built at contract 1.0.0 rejects the section at parse time, naming it (the older-same-major-engine rule, for free).
> - **The gate**: the start waits — after spawn, after the startup watch, and after any ACP handshake — for the probe to pass on the ENGINE-owned poll cadence (~100 ms); the instance reaches `running` only once it does. The wait is surfaced (a stderr note names the probe as it begins, and a second names the pass with the wait actually taken) and bounded (`--detach` returns ready-or-failed). A probe that never passes lands `failed` with the `readiness-timeout` cause naming the probe + the honest wait (also visible via `show`'s failed cause) — and that failure is TERMINAL: the Restart Policy is never consulted, because an adapter that launched but never became ready is a broken deployment a restart would replay. An agent that EXITS while the probe waits follows the ordinary crash path verbatim (`crashed` cause, Restart Policy consulted; the restart is queued for the engine cadence with its normal backoff — a diagnostic names the queued plan and warns that a host exiting before the next cadence pass does not execute it). Under `log capture = "off"` a `log-contains` probe is unsatisfiable and times out honestly — never a fake pass.
> - **New additive surfaces**: `hekma-adapter-api` → **0.3.0** (`CONTRACT_VERSION` 1.1.0; the `Readiness`/`ReadinessGate`/`ReadinessProbe` + per-kind types, resolved by validation); `hekma-adapters-hermes` → **0.3.0** with it (no change of its own: its `HermesAdapter` implements adapter-api's `AgentAdapter` trait, and the published 0.2.0 implements the 0.2 trait, which the engine's builtin adapter table, typed on the 0.3 trait, cannot hold); `hekma-engine` unchanged at its in-tree 0.9.0 (it ships as 0.12.0), BUT the public `TransitionCause` enum gains the `ReadinessTimeout { probe, waited_ms }` arm — **hosts matching `TransitionCause` exhaustively need the new arm** (the same rule the `DetachedResumed` arm announced). **Reader break, beyond the compile-time arm**: the `readiness-timeout` SERDE tag is new on the wire — an older binary (built against the pre-1.1.0 enum) that deserializes a newer engine's event stream or `--json` output containing a readiness-timeout transition fails with an unknown-variant error. Hosts that READ engine event data across versions must add the arm (or a `_` wildcard) before consuming 1.1.0 streams. **Conformance-report wire value**: the TCK report's `contract_version` field now carries `"1.1.0"` (it mirrors `CONTRACT_VERSION`); verification harnesses pinning the literal `"1.0.0"` need that literal updated. No new CLI verbs, no new exit codes.

> **Shipped in v0.12.0 — governance conformance vectors: the portable decision artifact.**
> Announced ahead of the release that shipped it:
>
> - **The governance vectors artifact** (`crates/hekma-engine/governance/vectors-v1.json` + its `.sha256` sidecar): a versioned, SHA-256-checksummed JSON document of 26 worked cases (15 decision, 11 derivation) generated FROM the engine's own evaluators and re-run against them by verifier tests on every run — byte-identical or red. It pins the eight budget/cost rules a Host must match (`threshold-ge`, `latch-per-scope`, `latch-re-arm`, `token-before-dollar`, `integer-micros`, `round-half-up`, `saturation`, `no-retro-repricing`), each covered by ≥1 case, with the full-cover assertion also enforced by the verifier.
> - **`enforce_budget` routes its decision half through the new pure `governance::decide`** (token dimension evaluated first, dollar second, each filtered by the `(dimension, scope)` latch) — one decision implementation shared with the artifact, so the two cannot drift by construction. Zero behavior change: the pre-existing budget/cost/breach test battery passes unchanged, and the single-evaluator guard tests were re-pointed to pin the new architecture (the evaluators live in the decision core; the choke point routes through `decide`). The record-first-then-act halves stay in the supervisor.
> - **New additive engine surface** — `hekma-engine` → **0.12.0** (the in-tree 0.9.0 step; crates.io sees one hop from 0.7.0): `governance::decide` with the `GovernanceInput`/`GovernanceOutcome` types, `run_derivation`, `canonical_json`, `generate`, `checksum_file_content`, the `governance_vectors_checksum()`/`governance_vectors_json()` accessors, the `GOVERNANCE_VECTORS_*` constants, and the case/document schema types. Additive only; no exhaustive enum gained an arm.
> - **New CLI verb** `hekma agent governance-vectors [--json]`: the human path prints a summary (version, checksum, case mix, artifact path); `--json` prints the canonical bytes verbatim, so `hekma agent governance-vectors --json | sha256sum` reproduces the published checksum exactly.
> - **Release + docs**: the artifact and its sidecar ship as release assets (the sidecar inside the published checksums manifest); a new CI job verifies the sidecar and parses the artifact as a stand-in Host; `docs/governance.md` documents the schema, the pinning flow, and the versioning policy (additive cases = a minor bump; any expected-output/input/schema change = a major bump, announced).

> **Shipped in v0.12.0 — graceful stops of paused agents (serve shutdown honesty).**
> Announced ahead of the release that shipped it:
>
> - `hekma serve` killed PAUSED agents without a graceful stop at shutdown: the drain plan enumerated only `Running` rows, so a paused agent skipped every ladder pass and was then SIGKILLed by the engine-exit kill-on-drop teardown — no graceful window, no stop transition, and a phantom `paused` row over a dead process. Two fixes compose: the drain now takes `Paused` rows through the SAME bounded ladder (the host's signal notice, zero-agent note, and still-alive roll-up name the paused scope), and the engine's stop path RESUMES a real suspension before the ladder — POSIX holds a signal to a `SIGSTOP`ped process pending until `SIGCONT`, so the graceful `SIGTERM` could never be delivered to a suspended agent and a stop from `paused` ALWAYS escalated to a forced kill (a direct `hekma agent stop` of a paused instance hit the same wall). The resume is best-effort and surfaced; on Windows the best-effort pause never suspends, so the resume is the documented no-op there and the ladder is unchanged.

> **Shipped in v0.12.0 — concurrent `config set` no longer silently loses keys.**
> Announced ahead of the release that shipped it:
>
> - `hekma agent config set` (any engine) serialized its read→merge→write of the instance `config.toml` only per-write (the atomic rename prevents a torn file, not a lost update): two concurrent set processes — two operators, an operator + a script — could interleave as A-reads/B-reads/A-writes/B-writes, and B's document silently dropped A's key while BOTH commands exited 0 (reproduced live: 12 parallel CLI writers on distinct keys landed only 10, different keys lost per run; the regression pin loses a key on 6/6 runs on main). The load→set→write sequence is now serialized across processes by a per-instance advisory write lock (`config.toml.lock` beside the config, the `host.lock` pattern: the OS releases it when the holder dies, the residue file is re-acquired never refused, and a stuck holder times out within the store's 5s busy-wait discipline with a typed Store error instead of an unbounded hang).

> **Shipped in v0.12.0 — the host-mode service surface (hekma-engine 0.12.0).**
> Announced ahead of the release that shipped it:
>
> - **`SpawnSpec.inherit_env`** — new public field on the exhaustively-constructed `SpawnSpec` (exhaustive constructors need it): `true` keeps today's `Command::envs` semantics (the child sees the engine's whole environment plus the mapped keys); `false` clears the environment first and applies ONLY the declared mappings — the long-running Host hard-sets `false` so every hosted child gets a minimal, manifest-declared environment (story 17-2's `child_env_allowlist` seam).
> - **`RegistryError::ServeOptionsOpenTimeOnly`** — new variant on the exhaustive `RegistryError` enum (hosts matching exhaustively need the arm or `_`): the typed refusal for applying serve options to a supervisor whose lifecycle already began or twice on the same supervisor. Never reachable through the shipped open paths (`open`, `open_with_diagnostics`, `open_with_options` all apply once, on a fresh supervisor, before any lifecycle).
> - **`SpawnRecord.owner`** — new public field on the exhaustively-constructed `SpawnRecord` (exhaustive constructors need it): `Option<ProcessFingerprint>` naming the ENGINE PROCESS supervising the record (schema v10's `owner_pid`/`owner_start_time` columns; `None` for pre-v10 rows and degraded start-time reads). Read by orphan adoption as the LIVE-OWNER boundary — see the live-owner block below. Stop semantics are unchanged: a no-handle stop re-acquires the process on demand.
> - **`ProcessBackend::self_fingerprint` / `ProcessBackend::probe_alive`** — two new methods on the `ProcessBackend` port (implementors need them): this process's own fingerprint (the owner stamp the spawn path writes), and a no-handle live-identity probe (`adopt`'s exact pid + start-time check) for the owner-liveness gate.
> - `hekma-engine` → **0.12.0** — v0.11.0 published 0.7.0, so this surface (new fields, arms and required trait methods: breaking for hosts that construct, match or implement them) took the next in-tree slot (0.8.0); crates.io sees it in the one-hop 0.7.0 → 0.12.0 release with everything after it.

> **Shipped in v0.12.0 — the live-owner adoption boundary (cross-engine supervision honesty).**
> Announced ahead of the release that shipped it:
>
> - Any `hekma` command that opened an engine over a state directory re-adopted EVERY live write-ahead spawn record — including ATTACHED agents a LIVE engine process was still supervising elsewhere (a running `hekma serve`, an embedding, a long-lived command) — re-arming kill-on-drop for them, so the first benign command (`hekma agent list`, `show`, …) STOPPED that agent at its own exit. The boundary: the spawn record now carries its supervising OWNER engine's process fingerprint (schema v10, additive nullable columns), and orphan adoption SKIPS a non-detached record whose owner is still alive elsewhere (surfaced as a diagnostic naming the owner pid). Benign commands leave a live owner's agent alone; an explicit `stop` keeps its exact previous meaning — a stop that finds no handle re-acquires the process on demand by its spawn-record fingerprint and runs the real ladder, so cross-engine stops still terminate the agent and the terminal state stays truthful. Dead-owner records (the crashed-engine case adoption exists for) adopt byte-for-byte as before, and detached records ignore the owner entirely (adoption stays disarmed).

> **Shipped in v0.12.0 — transition-append compensation (durable-state honesty).**
> Announced ahead of the release that shipped it:
>
> - When a lifecycle transition's durable event append fails AFTER the store commit (the store already settled the new state; `instance.log` could not record it), the engine now **compensates the row back to the prior state** — the registry never disagrees with the last durably-landed event — and the surfaced typed `Log` error **names the compensation**. If the compensating write fails too, the error **names both failures** and the row stays honestly at the new state (no retry loop, no fabricated event: a synthetic append would trust the medium that just failed). The success path is byte-identical — no new events, no ordering changes. Library surface: error detail text only; no new variants, no API change.

> **Shipped in v0.12.0 — between-commands raw-log backlog: bounded follow prime.**
> Announced ahead of the release that shipped it:
>
> - `logs --follow`'s raw fallback cursor no longer primes at the file's current end: it starts at the last N complete lines of `agent.log` (default 200, `HEKMA_LOGS_BACKLOG_LINES`), so output written between commands — while no engine session held a tailer — streams at follow start under the same once-per-session un-attributed qualifier. A gap larger than the window streams only its last N lines and the qualifier names the skipped-beyond count; a partial trailing line is never primed; a garbage env value falls back to the default with a stderr note naming it. The engine's live-capture guard keeps a fresh attributed capture byte-identical, and the one-shot `logs` is untouched. (Landed in #298; announced here per the release-notes discipline.)

> **Shipped in v0.11.0 — conformance kit hardening (the TCK's third-party surface).**
> Announced ahead of the release that shipped it:
>
> - **`hekma-conformance` additive surface** (path-only crate, no crates.io bump): `run_conformance_with` + `TckConfig` (per-section timeout, a CALLER-OWNED state root, typed section selection) — the default `run_conformance` stays byte-identical; the report shape is unchanged (schema_version 1, subsets yield fewer entries). Caller roots must be FRESH (empty) and are exclusively one run's — a non-empty or uncreatable root is a named stage failure, which also kills the stale-artifact false-pass and fixed-name-collision classes.
> - **Read routing + error honesty**: every read with an existing public seam routes through it (log polls via `read_agent_log`, metering source via `fleet_entry`, the `--dump` pair via `adapter::resolve` with documented resolve-from-source semantics); DB errors no longer masquerade as zero rows (named errors, propagated immediately); pre-section failures carry their own stage prefix (state root / engine open / registration / capabilities / snapshot read — no more blanket "registration failed").
> - **The `--dump` subject-delivery proof convention** (Adapter Contract docs): a manifest adapter that declares config delivery SHOULD provide a `--dump` seam; the TCK's memory section now proves the SUBJECT received the delivered values through it (dump-carrying adapters mapping `memory.dir` to a non-env target skip the leg honestly — the probe twin remains the proof).

> **Shipped in v0.11.0 — ACP verified against real OpenCode + Hermes agents.**
> Announced ahead of the release that shipped it:
>
> - **opencode is now a run-verified `acp`-kind agent** — opencode v2 ships a native ACP server (`opencode acp`); register it with `--kind acp`, `acp.command = opencode`, `acp.args = acp`. Verified end-to-end against `v2.0.28` (2026-10-16): handshake (its rich `initialize`/`session/new` shapes tolerated), a full prompt turn with the reply retained in the instance log, context-grain `usage_update` surfacing, clean stop. The pre-v2 manifest characterization remains documented for HTTP-native agents without an ACP mode.
> - **Hermes via `hermes-acp` is run-verified at `v0.21.7+500.g8f81791`** — register → start → full turn → clean stop plus context-grain surfacing; the migration path from the deprecated `hermes` kind now carries a real-run pin, not just the contract-twin proof.
> - **New opt-in turn-COMPLETION smokes** (`HEKMA_TEST_REAL_AGENT_TURNS=1`): drive a full prompt turn against the real `opencode`/`hermes-acp` binaries and assert the reply text lands in the retained log (reconstructed from the chunk stream — real agents split even a one-token reply across several updates). Default off with a visible skip note; binary presence alone never arms a possibly-costly model call. The existing register/start/send/stop smokes keep their skip-unless-present posture, and the real opencode dialect extras are pinned against the contract twin (`opencode-dialect` fake-agent mode) so tolerance is proven without the binary.
> - No engine behavior changed: the `acp` kind already tolerated everything the real agents sent; this change adds the PROOF and the docs (validation pins moved forward with fresh evidence in `docs/agents.md`).


> **Shipped in v0.11.0 — detached continuation (run persistence, honest logs between commands, paused-stray handling, supervision indicator).**
> Announced ahead of the release that shipped it:
>
> - **Detached instances are now ONE Run across commands.** The Run id is persisted with the write-ahead spawn record (state-schema v9, an additive nullable column) and every later command's adoption **resumes** it instead of minting a fresh one — per-run token/dollar totals no longer reset per command, and a budget breach that already fired for that Run is spent (the breach latch seeds from the instance's breach log, which keys events by run id: once per Run, not once per command). A genuine stop→start or Restart-Policy restart still mints a fresh Run and resets the latch. A pre-upgrade (pre-v9) spawn record is minted once, persisted back, and noted once on stderr.
> - **`FleetEntry` gains `supervision`** — an ADDITIVE, absent-when-none field (`skip_serializing_if`): `detached` or `session` exactly when a live spawn record exists, omitted for a stopped/never-started instance (never an implied supervised). The values are the new PUBLIC `Supervision` enum (`hekma_engine::Supervision` — `Detached`/`Session`, kebab-case on the wire), so library consumers can match on the indicator without string-parsing. Surfaces as a compact human `list` column and a `show` row beside the additive `--json` field. The Story 4-3 frozen key-set assertions were re-pinned in the same change; no always-present key moved and the Fleet schema version stays `2`.
> - **`TransitionCause` gains `DetachedResumed`** — a new closed-vocabulary cause tag (wire `detached-resumed`) on the `paused → running` edge the engine drives at release of a DETACHED **operator-paused** handle (an operator-paused detached child is never left SIGSTOP-frozen and unsupervised between commands; adoption of a stranded paused row keeps it paused — never auto-resumes — and says so on stderr). **This is a new arm on an exhaustive `enum`** — hosts matching `TransitionCause` exhaustively need the arm (or `_`). A **budget-breach** pause is deliberately NOT resumed at release: the freeze holds into the enforcement-free between-commands window (surfaced with a note naming why), so the breach-driven spend-stop is never un-done where no enforcement exists.
> - **`logs --follow` watches the raw `agent.log`** — between commands a detached instance's output lands only in the raw capture; new raw lines now stream in a later command's follow (human and NDJSON alike; stdout stays pure NDJSON) with an un-attributed passthrough qualifier on stderr, once per session. The one-shot `logs` still reads the attributed capture only.
> - **Engine/host surface**: `Engine::read_raw_output_since` / `Blocking::read_raw_output_since` (new public methods); `SpawnRecord` gains the public `run_id: Option<RunId>` field (exhaustive constructors need it); the public `StateStore` trait gains a DEFAULTED `set_spawn_run_id(name, run_id, fingerprint)` method (compile-compatible; the UPDATE compare-and-sets on the spawn record's fingerprint so a concurrent stop→start's fresh Run id is never stomped, and the default body fails loud with a named unsupported-operation error, so a custom store that has not implemented durable Run identity surfaces it instead of silently degrading — the engine then keeps the documented pre-v9 mint-per-adoption posture). `hekma-engine` → **0.7.0** — a one-hop jump on crates.io (0.4.0 → 0.7.0; the intermediate 0.5.0/0.6.0 bumps were in-tree version reservations only, never published — everything they announced ships here).
> - **Memory attach/detach × start cross-process atomicity (spec 15-6)** — the real CLI shape (one Engine per command, one state dir) raced `hekma agent start` against `hekma agent memory attach`/`detach` across the only shared state, the SQLite file; the windows are closed there with the crash-atomic `BEGIN IMMEDIATE` pattern. **Four new `StoreError` variants** — `MemoryBackingHotSwap`, `MemoryBackingChangedUnderStart`, `StateConflict`, `Busy` — are new arms on the exhaustive enum, so external implementors matching `StoreError` need the arms (or `_`). **`EngineError::MemoryBackingChangedUnderStart`** is likewise a new arm on the exhaustive `EngineError` (retryable, names both sides of the race; CLI exit-code row 4, no new number). Every connection now opens with `busy_timeout` = 5000ms installed before the WAL pragma, and `SQLITE_BUSY` classifies into the typed `StoreError::Busy` — a concurrent CLI pair degrades to the bounded wait and a typed retry error, never a raw busy string. The in-process two-mutex lock model is untouched (AD-17/AD-18 stand).

> **Shipped in v0.11.0 — port-level memory-backing kind invariant (hardening batch).**
> Announced ahead of the release that shipped it:
>
> - **`StoreError::MemoryBackingKindConflict`** — new variant on the exhaustive `StoreError` enum (hosts matching exhaustively need the arm or `_`). The state store now enforces the memory-backing kind invariant BELOW the registry: a re-attach that changes the attached kind on an existing row is refused with this typed error (detach first, then attach the new kind) instead of silently replacing it. Same-kind re-attaches are unchanged, and the CLI's behavior is unchanged (the registry always guarded this) — only a caller driving the `StateStore` port directly could ever observe the refusal. `hekma-engine` → **0.7.0** (shipped in v0.11.0).

> **Compatibility notice — shipped in v0.9.0 (Adapter Contract v1 freeze; announced ahead per the deprecation policy).**
> Per the deprecation policy ratified by Islam on 2026-09-04 (*within a major, deprecations announced ≥1 minor ahead via CHANGELOG/RELEASE_NOTES + doc notices; removals only at next major; enforced by semver-checks CI*):
>
> - **The Adapter Contract is frozen at v1 (`1.0.0`)** (previously the `0.4.0` seed). The engine now **negotiates** at registration (FR-30): a manifest loads only when its `contract_version` **major** matches the engine's; a mismatch fails with both versions named and the rule quoted — *compatible iff the major versions match*. **Pre-v1 `0.x` manifests are not grandfathered** (the contract was never published under 0.x): set your manifest's `contract_version` to `"1.0.0"`. The parse is strict `X.Y.Z` (no `v` prefix, no `1`/`1.0` partials); prerelease/build suffixes parse and negotiate by major. See the new [Adapter Contract](docs/adapter-contract.md#versioning) page.
> - **New `--json` wire surface on the memory commands** — the ONE announced key-set edit (transferred from Story 5-1's DC-6 obligation, deferred by Story 5-2, and frozen with contract v1): `kt agent memory attach <name> --kind <kind> --json` emits a versioned document (`schema_version` `1`, `instance`, `kind`, `guarantee`, `dir`, `declared`) carrying the backing kind and guarantee level in their typed snake_case strings (`filesystem`/`native`, `managed_dir_byte_durable`/`home_persistence_only`); `kt agent memory detach <name> --json` emits the minimal versioned confirmation (`schema_version`, `instance`). Human output is unchanged. The Story 4-3 frozen key-set assertions were re-pinned to include these documents in the same change; every other frozen key-set is untouched.
> - **`[interaction].channel` gains the `"http"` value** (CP-6.5-a, additive vocabulary): an HTTP-native agent may name its real interaction transport. The engine does not branch on the channel in v1. Additive — nothing that parsed before stops parsing.
> - The CI `semver` job's toolchain cache is now keyed on the resolved `cargo-semver-checks` version, verified against the restored binary, and saved only after a real install (AI-3). The job now also runs an **armed in-repo baseline check** (`cargo-semver-checks --baseline-rev` against the contract-v1 freeze commit `4119db3`): any breaking change to the public `ktesio-adapter-api` surface vs the freeze baseline (removal, rename, signature change) fails CI during the pre-publish window — whether or not it was announced; announcement enforcement is review discipline until the crates.io baseline lets the gate diff release-to-release. The crates.io-published-baseline comparison stays dormant (notice-only) until the crates publish to crates.io (story 7-4).
> - **`ConformanceReport` (the conformance Test Kit's report) carries `contract_version`** — the Adapter Contract version the run was negotiated under. Additive and `#[serde(default)]` (empty = produced by a pre-field harness), so archived `schema_version: 1` reports still deserialize; the schema version stays `1` per the report family's documented bump policy. Third parties asserting on reports see one new key.
> - **`AgentAdapter` default lifecycle bodies return a new `Unavailable` reason string** (a frozen-v1 surface TEXT change, an announced, compatibility-neutral wording fix in place (the ratified deprecation policy's >=1-minor / remove-at-major clauses govern type and key-set removals, not correcting stale text)): the seed text `"lifecycle execution is not implemented until story 1-4"` — a stale development-story reference in a public error surface — is replaced by `"this adapter does not implement lifecycle ops (the trait's inert default body)"`. No types, variants, or key-sets change; only the human-readable `reason` text inside `AdapterError::Unavailable` produced by the trait's DEFAULT bodies (any adapter overriding the ops is unaffected). Code that string-matched the old seed text must match the new one.
>
> *Placement note (mechanics): this banner sits ABOVE the first `## ` heading on purpose — `scripts/generate_release_docs.py::upsert_release_section` inserts every generated release section directly above the first `## ` heading, so a `## Unreleased` heading would be pushed below the fold at the very next tag. The script never touches the header region, so the banner stays visible through the next release cut. At that cut, the release author moves this notice's content into the release section and deletes the banner.*

> **Embedding distribution — PUBLISHED (v0.7.0, 2026-09-09).**
> The epic's distribution capstone executed on Islam's explicit go (release issue #176): the three library crates are on crates.io. **Shipped in-repo:** the embedding quickstart — a complete host example at `crates/ktesio-engine/examples/embedding-quickstart.rs` that links only the engine's public facade (and nothing else — no test fixtures, no helper crates) and that CI compiles on all three OS legs and RUNS hermetically on ubuntu; the new [Embedding the engine](docs/embedding.md) documentation page (git-pinned dependency form, facade surface, event-bus contract, walkthrough); the publish runbook — every held action (publish-flag flip → `cargo publish -p ktesio-adapter-api` → `-p ktesio-adapters-hermes` → `-p ktesio-engine` → the `vX.Y.Z` tag → the Homebrew tap verification) written with exact commands, preconditions, and order in [the release process](docs/release-process.md#publishing-the-engine-crates); and the `ktesio-engine` in-repo semver baseline armed in CI alongside `ktesio-adapter-api`'s (each crate guarded against its own freeze commit — the engine's embedding surface froze with story 7-3, since its unpublished surface legitimately grew after the earlier contract freeze). Hosts depend on the published crates (`ktesio-engine = "0.1"`); the git-pin guidance remains as a fallback. The tag releases the `ktesio` CLI (0.7.0), the binaries, and the Homebrew tap update in the same sweep.

> **Epic 7 — the engine becomes an embeddable library: event bus, embed-clean guarantee, measured performance budgets.**
> Three headline surfaces of the embedding epic are new and shippable in-repo today (all three library crates now on crates.io):
>
> - **The engine event bus** (story 7-2): hosts and other Rust consumers can subscribe to the engine's committed events without polling — `Engine::subscribe()` (async, a raw broadcast receiver) and `Blocking::subscribe()` (sync, an `EventSubscription` whose `recv`/`try_recv` bridge through the engine runtime). Every payload is a versioned serde struct (`EngineEvent` wrapping lifecycle `TransitionEvent`, `BudgetBreachEvent`, and `UsageUpdateEvent` — each carrying its own `schema_version`, the exact wire shapes `kt --json` documents). The bus is bounded at `EVENT_BUS_CAPACITY` (1024): a subscriber that falls behind observes `Lagged(n)` naming the dropped prefix and resynchronizes at the tail — a slow subscriber can never stall supervision. Delivery is at-most-once in the crash window between a durable append and its publish; the durable record stays complete, the query APIs (`transition_events`, `budget_breach_events`, ledger reads) read the past directly, and `resync_events` (Epic 10, below) now heals that window in one call.
> - **The embed-clean guarantee** (story 7-3): the engine embeds into a host's process cleanly — it never reads stdin, never prints an interactive prompt, never detects or branches on a TTY, never mutates the host's process environment, and installs no process-global handlers or global state that could collide with a host runtime (several engines coexist in one process, each rooted at its own state directory). The full API is reachable behind the `blocking()` facade — the same surface `kt` itself drives — and CI audits that guarantee durably (a two-engine collision test, a source-level no-TTY/no-prompt/no-global-state audit with narrow named allowlist entries, and a whole-crate blocking-coverage inventory).
> - **The performance budgets are measured, not assumed** (story 7-5): the NFR-4 budgets — reads < 1 s on a 25-instance Fleet; supervision overhead ≤ 2% CPU and ≤ 50 MiB RSS per running instance — are benchmarked by a real harness (`crates/ktesio-engine/examples/perf-budgets.rs`) on a real running fixture, gated in CI by a dedicated ubuntu `perf-budgets` job whose JSON report is the measured record (reads p99 and RSS gate hard everywhere; CPU gates strict locally with the documented ×1.5 shared-runner tolerance over the median of three windows in CI). The measured figures and the gate policy are documented in [Testing](docs/testing.md#performance-budgets-nfr-4-story-75).

> **Epic 10 — embedder hardening: crash-window resync, host-owned diagnostics, ratified subscriber budgets.**
> Three new public surfaces of the embedding epic, additive throughout (the semver gate sees new items, never a breaking change):
>
> - **`resync_events` + `ResyncCursor`/`ResyncBatch`** (story 10-3): the one-call remedy for the event bus's documented at-most-once crash window — `Engine::resync_events(name, after)` / `Blocking::resync_events` read the instance's COMMITTED truth (transitions, breaches, ledger rows) past a per-family cursor and return it as the exact `EngineEvent` payloads the live bus delivers, plus the cursor to continue from (idempotent; serializes snake_case so a host can persist it). Crash-recovery reads are torn-tail tolerant — one unparseable trailing line carrying the torn-append signature (no final newline) is skipped, with the skip SURFACED on `ResyncBatch::torn_tail_skipped` (an additive `#[serde(default)]` field — archived batches still deserialize); every other malformed line is a typed error. A cursor past a family's committed count (a truncated/rotated log) is a typed error naming the family and both counts — never a silent re-delivery. Both combine orders are documented with their tradeoffs: subscribe-first is gap-free (dedup the overlap with your cursor), resync-first needs a quiescent agent to be gap-free.
> - **`DiagnosticSink` + `Engine::open_with_diagnostics` / `with_diagnostics` / `Blocking::with_diagnostics`** (story 10-2): route the engine's two stderr diagnostics (the DC-10 memory-delivery notice and the enforcement breadcrumb) into a host-provided `Arc<Mutex<Box<dyn Write + Send>>>` — same bytes, one line each. Install at open (in place before any supervision work) or rotate any time later (the outgoing writer is flushed on rotation); write errors AND write panics are best-effort swallowed (a host bug never unwinds through supervision); installing is one-way — it replaces, never removes, so returning to the stderr default means re-opening the engine. With no sink, the stderr behavior is byte-identical (pinned by a subprocess suite), and with a sink installed stderr stays silent.
> - **Ratified subscriber-active budgets** (story 10-3): the perf-budgets harness gains a subscriber-overhead addendum with three hard gates on the one-active-subscriber deltas vs the zero-subscriber baseline — CPU Δ ≤ 0.25 percentage points, RSS Δ ≤ 2 MiB, read-p99 Δ ≤ 100 ms per running instance (strict locally; the documented ×1.5 shared-runner tolerance in CI) — ratified from measured deltas recorded in [Testing](docs/testing.md#performance-budgets-nfr-4-story-75).
> - **Audit teeth**: the embed-clean audit pins the sink plumbing count==1 (the emission choke point, both routes into it, the single stderr default arm) and its stdio-reach scan covers fully-qualified, bare imported-path, and hand-written `_print` write forms — a stdio write via an imported path cannot evade the single-writer count.


> **ktesio-engine 0.3.0 — the epic-12 breaking release (published 2026-09-16, Islam's explicit go; announced ahead in the epic-12 PR).**
> The engine's crate version moves 0.2.0 → 0.3.0 to carry story 12-1's detached-start surface — the CI semver gate's crates.io loop flagged all three against the published 0.2.0 (its second real firing):
>
> - **`EngineError::DetachRefused` is a NEW variant on the exhaustive `EngineError` enum**: a `--detach` start of an engine-observed instance is refused with a named reason (its loopback metering listener dies with the CLI command — the same loud strand as adoption), never a silent fallback to attached. Host `match`es over `EngineError` need the new arm (or a `_` wildcard).
> - **`SpawnRecord` gains the pub field `detach`** — exhaustive struct literals over `SpawnRecord` in host code need the new field.
> - **`ProcessBackend::adopt` takes a second parameter (`detached: bool`)** — port-trait implementors must update the signature (the Windows backend's adopted shape is inherently drop-disarmed; the Unix backend uses the flag to re-hold a detached record's handle with its Drop disarmed).
> - Hosts on the crates.io pin move `ktesio-engine = "0.2"` → `"0.3"` (docs/embedding.md); the git-pin alternative is unchanged.

> **ktesio-engine 0.2.0 — the library's first breaking release (published 2026-09-15, Islam's explicit go; announced ahead in PR #181).**
> The engine's crate version moves 0.1.0 → 0.2.0 to carry the epic-11 surface extension that the CI semver gate flagged (its first real firing — first against the in-repo freeze baseline, then against the PUBLISHED 0.1.0 baseline once the crates.io release-to-release loop armed):
>
> - **`EngineError::ResumeUnsupported` is a NEW variant on the exhaustive `EngineError` enum** (AI-7, story 11-1): a `resume` on a PAUSED instance whose adapter declares pause `unsupported` for the current OS fails fast with a DEDICATED diagnostic — it names the state, the adapter's pause declaration, and the escape hatch (`stop` works without pause support) — instead of the bare pause-unsupported error that would strand the operator. Downstream `match`es over `EngineError` in host code need the new arm (or a `_` wildcard); NOTHING else on the engine surface moved (semver-checked release-to-release against published 0.1.0, and against the in-repo freeze baseline `bee7d48` on every push).
> - Hosts on the crates.io pin move `ktesio-engine = "0.1"` → `"0.2"`; the git-pin alternative is unchanged (see [Embedding the engine](docs/embedding.md)).
> - `ktesio-adapter-api` and `ktesio-adapters-hermes` are unchanged at 0.1.0 — no republish.

> **Hekma — the v0.8.0 rename (Ktesio → Hekma), shipped in v0.8.0.**
> The product formerly released as Ktesio ships as **Hekma**: the commands are `hekma` (primary) and `hkm` (short alias — same CLI, both standalone); the crate is `hekma` (the `ktesio` crate is frozen at 0.7.0 on crates.io, preserved, never yanked); the engine family continues its line as `hekma-engine` 0.4.0, `hekma-adapter-api` 0.2.0, `hekma-adapters-hermes` 0.2.0; the Homebrew formula renames in the same tap to `ktesio/tap/hekma`; docs live at `hekma.ktesio.dev`. **Ktesio remains the publisher** — Hekma is a ktesio.dev project; the license (Ktesio Noncommercial-Attribution License 1.0.0) is unchanged.
> **For `kt` users (deliberate, no compatibility window):** old `kt` binaries cannot self-update to 0.8.0 — release archives carry only the `hekma-*` family. Re-run the installer (`curl -fsSL https://cli.ktesio.dev/hekma/install.sh | sh`), or `cargo install hekma --force`, or `brew upgrade ktesio/tap/hekma`. **Your data is untouched** — the same state directory is read, nothing is moved or reset; `KTESIO_*` environment settings keep working (with new `HEKMA_*` aliases); JSON output, exit codes, the `KTESIO_USAGE` sentinel, `HERMES_HOME`, and the adapter contract are unchanged. Full details: the [migration guide](docs/migration.md).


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

- **New builtin `acp` kind** — any Agent Client Protocol (ACP) v1 agent runs under full supervision via `hekma agent register <name> --kind acp` + the `acp.command`/`acp.args` config keys. `send` = one `session/prompt` turn (returns immediately; chunks + stop reason stream to the log/events); `stop` sends `session/cancel` first; a concurrent second prompt is refused (typed, surfaced); permissions are denied with a surfaced diagnostic; a detached acp start fails to launch (exit 1) because the transport needs the pipes. Client capabilities advertised = the protocol default (no fs/terminal/elicitation in v1).
- **`EngineError::AcpTurnInFlight`** — new variant on the exhaustive `EngineError` enum (hosts matching exhaustively need the arm or `_`). Maps to exit-code row 4; no new exit code.
- **`SpawnSpec.pipe_stdout` (new public field) + `ProcessBackend::take_stdin`/`take_stdout` (defaulted trait methods)** — the ACP transport owns the child's stdio halves; every raw line still lands in the instance log. Defaulted methods keep existing backends compiling; exhaustive `SpawnSpec` constructors outside the crate need the new field. `hekma-engine` → **0.7.0** (ships in v0.11.0).
- **ACP metering**: `usage_update` is context-grain and surfaced only (never billed); billing-grade tokens (input/output/**cached**) come from the epic's tiered paths (observed base-URL / stderr sentinel); no source → the honest not-available marker. Cached tokens become first-class across parse/ledger/rate/budgets/surfaces for every kind.
- **Deprecation — the `hermes` kind is deprecated in favor of `--kind acp`.** Hermes Agent speaks the Agent Client Protocol natively (its `hermes-acp` entry point), so new registrations should use the `acp` kind (set `acp.command`/`acp.args` to the `hermes-acp` executable). The `hermes` kind keeps working **unchanged** — this is an announcement, not a removal — and per the CLI-surface deprecation policy it can be removed only at a future MAJOR release, announced ahead in these notes and the docs. Migration parity is shipped and tested with the `acp` kind: **metering** continues through the self-reported usage sentinel (under `acp` the sentinel channel is the agent's stderr, since its stdout is the ACP protocol stream; cached tokens included), and **memory delivery** continues through `HERMES_HOME` — the `acp` builtin maps the reserved `memory.dir` key to the same env var the `hermes` builtin does, so a `filesystem` Memory Backing attached to an `acp` instance reaches the agent's process environment identically (the `memory attach --json` `declared` fact reads `true` for both).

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

- The single canonical way to operate the Fleet is the agent runner under `kt agent …` — `kt agent list` and `kt agent show <name>` replace the removed top-level `kt list`/`kt show`, alongside `kt agent register`/`start`/`stop`/`pause`/`resume` and `kt agent config …`. See the [command reference](docs/commands.md) for the full agent-runner surface.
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
