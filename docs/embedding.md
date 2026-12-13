---
title: Embedding the Engine
description: Drive the Hekma engine as a Rust library — the facade surface, the event bus, and the hermetic quickstart example.
---

# Embedding the Engine

Hekma is a library first and a CLI second: the `hekma` binary is itself just an
embedder that drives the engine's public Rust facade. A hosting platform can do
the same — register agents, configure them, enforce token and dollar budgets,
subscribe to lifecycle events, and supervise processes, with no CLI, no TTY, and
no prompts. This page is the quickstart; the flow-level guarantees are covered
in [Architecture](architecture.md).

## Adding the dependency

Depend on the released version:

```toml
[dependencies]
hekma-engine = "0.13"
```

Prefer to track `main` between releases? Pin the repository to a
**full-length commit SHA**, never a branch: a pinned `rev` makes your build
reproducible and upgrades deliberate (the engine's public surface is
CI-guarded against breaking changes between freezes, but a moving target is
still a moving target).

```toml
[dependencies]
hekma-engine = { git = "https://github.com/Ktesio/hekma", rev = "<full commit SHA>" }
```

**Which SHA to pin:** the engine's current surface freeze is the 2026-09-22
merge commit — the CI semver gate guards the public surface
against that exact baseline. Pin **any commit at or after it**; the newest
`main` commit you are comfortable with is the right default. To fetch a
current full SHA to pin:

```bash
git rev-parse origin/main
```

(paste the full 40-character output as your `rev`). The published and
in-repo forms compile against the same facade — see the [changelog](
../CHANGELOG.md) banners for what moved in 0.2.0 and 0.3.0
(`EngineError::ResumeUnsupported`, then the 0.3.0 detached-start surface:
`EngineError::DetachRefused`, `SpawnRecord.detach`, and the
`ProcessBackend::adopt` signature — exhaustive `match`es over
`EngineError` need each new arm). The ACP backend (the `acp` builtin kind,
shipped in 0.7.0) grows the surface additively the same way: `EngineError::AcpTurnInFlight`
is a new exhaustive-match arm (exit-code row 4 — a second prompt while an
`acp` turn is in flight), `SpawnSpec` gains the `pipe_stdout` field (the ACP
transport owns the child's stdout; exhaustive struct literals need it), and
`ProcessBackend::take_stdin`/`take_stdout` are NEW DEFAULTED trait methods
(existing backends compile unchanged). The new builtin `acp` kind registers
like any native kind and needs no contract negotiation.

The **0.7.0** detached-continuation surface grows the embedding API the same
additive way — three things a host needs to know before pinning it:

- **`SpawnRecord.run_id: Option<RunId>` is a new PUBLIC field** — exhaustive
  struct literals constructing a `SpawnRecord` (a custom `StateStore`
  returning synthetic records, a test fixture) need the field. `None` is the
  honest "no current Run"; the engine mints and persists one on first
  adoption of a pre-v9 record.
- **`StateStore::set_spawn_run_id(name, run_id, fingerprint)` is a NEW
  DEFAULTED trait method** — existing store implementations compile
  unchanged, and the default body fails LOUD (`StoreError::Backend` naming
  the seam) rather than silently returning `Ok`: a store that has not
  implemented durable Run identity surfaces the write failure through the
  engine's diagnostic path, keeping the documented pre-v9
  mint-per-adoption posture. The SQLite implementation compare-and-sets on
  the spawn record's fingerprint, so a concurrent stop→start's fresh Run id
  is never stomped by a stale adoption mint.
- **A SEMANTIC change hosts should model**: pausing a DETACHED instance now
  holds only while an `Engine` object for it is alive. Dropping/releasing
  the engine SIGCONTs an OPERATOR-paused detached child before the handle
  is released (recording the `paused → running` edge under the new
  `TransitionCause::DetachedResumed` arm — exhaustive `TransitionCause`
  matches need it); a BUDGET-BREACH-paused child deliberately stays frozen
  into the enforcement-free window instead. A host that keeps long-lived
  `Engine` objects gets the old hold-forever behavior for free; a host that
  opens an engine per operation gets the release semantics above.

**0.12.0** (published with Hekma v0.12.0) is a breaking minor for hosts, one
hop from the published 0.7.0: the in-tree 0.8.0–0.11.0 steps were never
published. Exhaustive `match`es need new arms (among them `EngineEvent::Run`,
`BreachAction::Block`, new `TransitionCause` arms); a custom `ProcessBackend`
must implement the new required `self_fingerprint` and `probe_alive`; struct
literals need the new public fields (among them `SpawnSpec.inherit_env`,
`SpawnRecord.owner`); `RunId::mint` returns the ULID shape; and `state.db`
migrates one way. The
[changelog](../CHANGELOG.md) lists every change under v0.12.0.

**0.13.0** (published with Hekma v0.13.0) is additive for hosts: nothing a
0.12.0 host builds, matches or implements changes, and `state.db` keeps its
schema. It adds the reads behind the live views: `Engine::run_verbs`,
`plan_verb`, `run_rates`, `latched_since`, `resolve_run_suffix`,
`calls_summary`, `usage_for_period` and `explain` (each with its blocking
twin) and the types in `hekma_engine::domain::insight`; `BudgetView`'s
`limit_uses()`, `limit_uses_with()` and `tightest()` (with `LimitUse` and
`ScopeUsage`); `EngineEvent::kind`
and `ENGINE_EVENT_KINDS`; `TransitionEvent::engine_line_text`; and
`owner_only_file_check_applies()`. The
[changelog](../CHANGELOG.md) lists them under v0.13.0.

Two things to know before depending: the engine's minimum supported Rust is
**1.96.1** (the workspace `rust-version`; any toolchain at or above it
builds), and Hekma is fully open source under the
[Apache License 2.0](../LICENSE) — free for commercial use, with an
explicit patent grant.

Only `hekma-engine` is needed. It is a normal Rust dependency — the engine
never touches your TTY, never reads stdin, holds no global process state, and
several engines can live in one process side by side, each rooted at its own
state directory.

## The facade surface

Open an engine with `Engine::open(base)` and either call its `async` methods on
your own runtime or take `engine.blocking()` for a synchronous view — the same
surface `hekma` uses. The capabilities you will reach for first:

| Facade | Purpose |
|--------|---------|
| `Engine::open(base)` | Open (or create) an engine rooted at a state directory; `None` uses the OS default. A writable engine runs the retention pass (compacting ended Runs past the Run window, deleting calls files past the calls window) at open and then about once a day while the process is awake, with the metering proxy on or off; a read-only engine runs none, and shutdown stops it. A panic in the crash-detection reaper (its poll, a delayed restart, the provider-host refresh, its own task) is reported on the diagnostic sink installed at the time; one that poisoned the engine's locks (every later call panics) is reported once and ends the reaper; only a new process recovers. |
| `Engine::open_read_only(base)` | Open a READ-ONLY engine over the same facade: a `query_only` connection, a closed store writer (every write returns a typed error, never a panic), no orphan adoption and no crash-detection reaper — it never touches a process another engine supervises and never writes `state.db`. A missing `state.db` reads as an empty fleet and creates nothing; a `state.db` below the current schema answers `StoreError::NeedsMigration` (a writer must open it first). A live instance's current-Run totals come from its persisted Run id. This is how `hekma`'s read commands open the state while a Service Host owns the writes. |
| `register` / `register_with_adapter` | Register an instance under a built-in adapter kind or a manifest (`adapter.toml`) directory. The built-in kinds include `hermes` and `acp` (any Agent Client Protocol v1 agent — set the `acp.command`/`acp.args` config keys; no contract negotiation). |
| `set_config` / `effective_config` | Write and read the unified configuration (budgets, rates, model keys) with per-leaf provenance. |
| `note_secret_revealed` / `Blocking::note_secret_revealed` | Before showing an instance's custodied provider key ([key custody](run-keys.md#key-custody-preview--not-yet-supported), a preview), record one `EngineEvent::SecretRevealed` naming the secret, never its value; returns the event, or `None` when the instance custodies nothing. A start that custody refuses returns `EngineError::Custody` with the remediation, before any state change. |
| `harden_host_memory()` | A free function: on Linux, mark the process non-dumpable with a core-dump limit of 0 (it holds custodied keys in memory); elsewhere, nothing. `hekma serve` calls it at start; an embedding host may call it too. |
| `start` / `stop` / `pause` / `resume` | Drive the lifecycle; `stop` takes a graceful-shutdown window and kills the whole process group. |
| `shutdown` / `Blocking::shutdown` | Stop EVERY live agent through the same bounded ladder in one call — the graceful half of the embedder contract (below). |
| `start_detached` / `Blocking::start_detached` | Spawn an instance that outlives your engine handle when it is dropped without a shutdown (a crash); `shutdown` stops it like any other; refused with `EngineError::DetachRefused` for engine-observed instances. See the host duty below. |
| `subscribe` / `Blocking::subscribe` | Receive the event stream (below). |
| `resync_events` / `Blocking::resync_events` | Backfill the committed events a subscriber missed (below). |
| `with_diagnostics` / `Blocking::with_diagnostics` | Route the engine's two stderr diagnostics into your own writer (below). |
| `fleet` / `instance_status` | Read per-instance rows — state, usage, budget remaining, metering source — what `hekma agent list` renders. |
| `budget_breach_events` / `transition_events` / `read_agent_log` | Query the durable records directly (a `subscribe` sees only later commits; the query APIs reach the past). |
| `open_child_run` / `close_run` / `run` | Open a child Run under a supervised Run for one unit of your own work (`ChildRunRequest`: parent, caller labels, per-run ceilings, an external id for idempotent retries), close it, and read any Run (`RunView`: depth, status, Anomalies, labels, limits, subtree usage). Refusals are a typed `RunError` with a stable `code()`. See [Runs](runs.md). |
| `label_run` / `select_runs` / `instance_run` | Bind and unbind labels on one Run as the Operator (`LabelChange`: `set` and `remove`, plus a dry run), returning a `LabelOutcome` (the labels after and before, and whether they changed); resolve a `Selector` (`key=value,…`) to the open Runs carrying every term (at most `MAX_SELECTED_RUNS`, else `RunError::TooManyRuns`); and read the open Run of an agent. Each bound `Label` carries its `origin` (`config` or `label-verb`). See [Runs](runs.md#bound-labels). |
| `list_calls` / `call` | Read the [metering proxy's](metering-proxy.md#reading-the-records) per-call records: a `CallsQuery` (filters, the `problems` view, a cursor and a limit) answers a `CallListing`, and `call(call_id)` one `CallRecord`. Refusals are a typed `CallError` with a stable `code()`. Both take no engine lock and work on a read-only engine; `Blocking` has both. |
| `send_input` / `attach_memory` / `detach_memory` | Interaction and memory wiring, where the adapter declares support. For an `acp` instance `send_input` dispatches one ACP `session/prompt` turn and returns immediately (the turn streams asynchronously); a second prompt while a turn is in flight is refused with `EngineError::AcpTurnInFlight`. |

Every method returns a typed `Result` — the engine reports partial failures
with a reason and a remediation instead of panicking.

**One writer per process — and the CLI's Service Host.** Each engine you open
runs its own store writer. The `hekma` CLI never opens a
writing engine: while a Service Host serves a state directory, every CLI
write goes through it, and the CLI auto-starts one when none runs. If your
program opens its own (writing) engine on a directory a `hekma serve` — or an
auto-started host — also serves, the two serialize through SQLite's write
lock (the 5 s busy timeout), and each supervises only the agents it started
or adopted. Prefer one owner per state directory: drive the host's Control
API (see [the Control API](control-api.md)), or give your engine its own
state directory.

### The detached-start host duty

`start_detached` spawns a supervised agent whose handle is **disarmed**: an
engine dropped without `shutdown`, or a crashed process — yours, or any later
engine that re-adopts it from the write-ahead record — leaves the process
alive. `shutdown` stops it like any other agent, and `shutdown_for_handoff`
releases it only when it runs in its own Shim. That survival is the feature, and it has a cost the engine states but
cannot itself cover: **between engine lifetimes there is no crash detection, no
budget enforcement, and no event delivery** — supervision is command-scoped.
A host that starts agents detached owes its operators the same honesty: keep
the enforcement window visible wherever the option is offered, and remember
that a detached instance's usage ledger only advances while some engine holds
it. `start_detached` is refused outright (`EngineError::DetachRefused`) for
engine-observed instances, because the metering proxy their `base_url` points
at lives inside the starting engine and would leave it on a dead port — start
those without detaching. An embedder runs the proxy on an ephemeral port by
default; see [The metering proxy](metering-proxy.md).

## The event bus

`engine.subscribe()` hands you a receiver over a bounded, ordered event bus.
Four rules cover the whole contract:

1. **Subscribe before it happens.** A receiver observes only events committed
   after it subscribed, in commit order, per-instance FIFO. Anything earlier is
   readable through the query APIs.
2. **Payloads are versioned structs.** Every event carries a `schema_version`
   and is one of: a lifecycle transition, a budget breach, a committed usage
   measurement, or a Run event (`EngineEvent::Run`: a Run created, its depth,
   status, Anomalies or bound labels changed, a confirmed usage figure was
   submitted (`reconciled`, whose cause names the source and the reference), or
   it ended — published right after
   the event that caused it; a `labels-changed` event carries the bound labels
   after and before (`prior_labels`) and its cause, `label-verb` or `config`),
   or a reveal (`EngineEvent::SecretRevealed`: a custodied provider key was
   revealed, naming the instance and the secret, never the value)
   — the exact wire shapes `hekma --json` documents.
3. **A slow subscriber never stalls supervision.** The bus is bounded; if you
   fall more than its capacity behind, your next receive observes `Lagged` and
   resynchronizes at the tail — the dropped events stay readable in the
   durable logs. Drain promptly or poll `try_recv` on your own cadence.
4. **Delivery is at-most-once in the crash window — and recoverable.** Events
   are appended to the durable record first, then published; a process crash
   between the two loses that one event from the *stream*. The durable record
   stays complete, and `resync_events` (below) heals the window in one call.
   Treat the stream as a live notification surface, with the resync as your
   gap remedy.

## Healing the crash window: `resync_events`

Rule 4 above leaves a gap: events committed while nobody was subscribed (or
while your subscriber's process was down) never reach the stream. The engine
ships the remedy — one call reads the instance's COMMITTED event records (the
same truth the query APIs serve: transitions, breaches, ledger rows) and
returns them as the exact event payloads the live bus delivers:

```rust
use hekma_engine::{Blocking, ResyncCursor};

// 1. Subscribe live FIRST — the gap-free order. Every commit from this
//    moment reaches the stream, whatever the backfill does afterwards.
let mut events = facade.subscribe();

// 2. …then backfill everything committed before it. The backfill overlaps
//    the live stream, so drop the overlap yourself: skip each family's
//    first `cursor.<family>` backfilled records against your own position
//    bookkeeping (or key on the records' own identity fields).
let batch = facade.resync_events("my-agent", ResyncCursor::START)?;
```

The contract, in five rules:

1. **Committed truth only.** A read-side helper over the same durable records
   the query APIs return — the bus is untouched. An event whose append failed
   never appears in a backfill either.
2. **Ordering is exact per family; the combined order is your choice, with
   named tradeoffs.** Transitions, breaches and usage updates each come in
   commit order — the same
   orders the stream guarantees. Across families the batch is family-major
   (transitions, then breaches, then usage): the durable record carries no
   global cross-family sequence, and the engine does not fabricate one.
   * **Subscribe first, then resync** is the *gap-free* order: every commit
     after the subscribe reaches the live stream by construction, and the
     backfill merely overlaps it — you see duplicates, never gaps, and you
     dedup the overlap per family with your own cursor bookkeeping (the
     sample above). **Gap-sensitive hosts should use this order.**
   * **Resync first, then subscribe** has no seam duplicates — the backfill
     is precisely the prefix and the live stream precisely the suffix — but
     it is NOT gap-free: a commit landing between the `resync_events` call
     returning and your `subscribe()` is delivered by *neither*. Use it only
     across a quiescent agent (stopped/paused, no traffic) or accept the
     window consciously.
3. **Cursor-based and idempotent.** The returned batch carries a
   `ResyncCursor`; pass it to the next call and the already-consumed prefix is
   skipped, so re-running a resync never re-delivers. Persist the cursor
   across your own restarts if you like (it serializes snake_case). A cursor
   below a family's committed count backfills the suffix; a cursor ABOVE one
   (the log was truncated or the ledger rotated away) is a typed error naming
   the family and both counts — never a silent clamp, which would re-deliver
   from zero or silently skip records. Resetting to `ResyncCursor::START` is
   your deliberate choice.
4. **The record is the state database.** Transitions, breaches and usage
   are rows in `state.db`, each committed in one transaction with its outbox
   entry, so a crash can no longer tear a record in half. The batch's
   `torn_tail_skipped` field stays on the wire for compatibility and is
   always `false`. (`instance.log` and `breaches.log` are still written, after
   each commit, as human-readable mirrors; the helper does not read them.)
5. **Per-instance — and per-family honest.** `name` scopes the read; a
   Fleet-wide backfill is your loop over instances. An unregistered name
   fails `NotFound` rather than reading as a silent empty backfill. And the
   batch is one point-in-time view: the three families are read from one
   database snapshot, so they are consistent with each other.

## The diagnostic sink

The engine writes two kinds of operational diagnostics — a DC-10 notice when an
attached filesystem memory backing cannot be delivered to the agent, and
enforcement breadcrumbs: a budget-breach action (pause/stop) that could not be
honored, a `block` wire fence raised (or not raised, so the breach acted as
`warn`), and a Run's labels that could not be bound or updated. With no
sink installed they go to **stderr**, byte-for-byte as they always have;
nothing is written to stdout, ever. A host that owns its stderr (for a daemon,
a GUI, a log pipeline) can route them into its own writer:

```rust
use hekma_engine::{DiagnosticSink, Engine};
use std::sync::{Arc, Mutex};

// Any std::io::Write works — a file, a channel, an in-memory buffer.
let sink: DiagnosticSink = Arc::new(Mutex::new(Box::new(std::io::sink())));

// Either install at open (the airtight form — in place before any
// supervision work, including orphan adoption and the crash reaper):
let engine = Engine::open_with_diagnostics(Some(state_dir), sink.clone())?;

// …or install/rotate on an already-open engine:
engine.blocking().with_diagnostics(sink);
```

The contract, in five rules:

1. **Exact texts.** Each diagnostic arrives as one full line — the same
   `[hekma] `-prefixed text stderr would have received, `\n`-terminated. A
   sink that mirrors its input reproduces the default output byte-for-byte.
2. **Opt-in, additive — and one-way.** Installing nothing changes nothing;
   the default path is pinned by CI as byte-identical to the historical
   engine. Installing REPLACES whatever sink is installed (that is how you
   rotate writers mid-flight; the outgoing writer is flushed before the swap
   so its buffered bytes are not lost), but there is **no uninstall** back to
   the stderr default — a host that wants the default back re-opens the
   engine, or installs its own writer that emits to the process's stderr.
3. **Thread-safe by construction.** The sink is an `Arc<Mutex<Box<dyn Write +
   Send>>>`, so the engine can emit from any supervision thread and you can
   clone the `Arc` to share one sink across engines. Diagnostics are rare —
   the lock is never a hot path.
4. **Never re-enter the engine from the writer.** Emissions happen while the
   engine's supervisor lock is held; a `write` that calls back into the engine
   would deadlock. Forwarding the line to your own channel or lock is fine.
5. **Best-effort, like the diagnostics themselves.** A write error is
   swallowed — and so is a PANIC in your writer's `write`/`flush` (the engine
   catches it: a host bug must never unwind through supervision, and the same
   sink keeps receiving later diagnostics) — so supervision never fails or
   blocks on a broken sink. No diagnostic is ever the durable record of
   anything — the transition, breach, and usage logs remain the authoritative
   copies, readable via the query APIs.

## Shutdown: the embedder contract

Dropping an `Engine` is a **kill-on-drop teardown**: every attached agent's
process group is terminated outright — no graceful window, no stop
transition. The exception is an engine opened with `EngineOptions::shim_exe`
(the Shim preview): an agent launched through a Shim keeps running when the
engine is dropped, because its Shim owns it, and the next engine reconnects to it;
only an explicit stop or `shutdown` ends it. `Drop` cannot run a stop ladder (it must not block), so the
graceful path is a contract the embedder owns:

- **Stop before drop.** An embedder that wants graceful stops calls
  `shutdown` first and drops the engine only after it settles. This is the
  same discipline `hekma serve` follows on its shutdown signal — the host's
  drain is a thin delegate to the engine method.
- **`shutdown(window, notes)`** runs the per-agent stop ladder for the whole
  fleet in one call: every `running` **and** `paused` row (a paused row is
  resumed first, so the graceful signal can be delivered), one agent at a
  time in fleet order, then one re-enumeration pass for newcomers, then an
  honest roll-up of anything still alive. Worst-case wall clock is the sum
  of the windows — the ladders serialize under the engine's supervision lock
  either way.
- **Outcomes, not just an `Ok`.** The drain never aborts on one
  un-stoppable agent; it returns a `DrainOutcome` per instance —
  `Graceful`, `Forced` (the window elapsed and the ladder escalated),
  `ExitedOnItsOwn`, `Unverified`, or `Failed` with the reason — so a failed
  stop degrades the shutdown's tidiness, never its honesty.
- **Handoff Mode: `shutdown_for_handoff(window, notes)`** stops the metering
  proxy as `shutdown` does, then releases every agent held through a Shim
  (no stop is sent; the agent keeps running for the next engine, which
  reconnects to it on open) and drains every agent still held directly. It
  returns a `HandoffShutdown` with the `released` names and the drain's
  `outcomes`.
- **In-place upgrades: `shutdown_for_upgrade(window, notes)`** is
  `shutdown_for_handoff`, except that the metering proxy's listening socket
  is not closed: it stops accepting and is returned (as a
  `std::net::TcpListener`) for the engine that replaces this one, which
  serves on it through `MeteringProxyOptions::inherited_listener`
  (`InheritedListener::new(socket)`). A connection that arrives in between
  waits in the socket's backlog. `hekma_engine::handoff` is the channel the
  Service Host uses to pass that socket and its host lock to its successor.
- **After a crash or a Handoff Mode stop: `EngineOptions::host_posture`.** An engine that owns the
  data path (a Service Host) passes its Handoff Mode
  (`HandoffPosture::On`, `Off`, or `Unset` when the Operator chose none).
  The open records it in the state directory before adopting anything, and
  first reads what the previous owner recorded: `host_recovery()` returns
  `HostRecovery { previous, adopted, detached, skipped, .. }`, where `previous` is `Unknown`,
  `Live` or `Gone { handoff }`, and `skipped` names the agents the open
  found running but did not reconnect to (another live engine supervises
  or leases them, or their Shim stayed busy); this engine holds no handle
  for them. When it is `Gone { handoff: false }`, call
  `clean_up_after_crash(name, window)` for each adopted agent: the
  ordinary stop, recorded with the `engine-crash` cause. `adopted` never
  includes detached starts: those are listed apart in `detached`, are always
  kept and never cleaned up; reconnecting to them is work that records the
  event on its own, which counts them in `runs_detached`, not in
  `runs_adopted`. The same applies after a normal Handoff Mode stop, when the
  released agents are adopted. `HostRecovery`
  also names the agents whose Shim was gone (`shims_lost`) and counts the
  proxied calls the open closed (`calls_closed_crash`,
  `calls_closed_recovered`). Then call `commit_recovery(runs_cleaned)` once:
  it commits and publishes one `EngineEvent::Recovery` summing it up, or
  returns `None` when the previous owner is still alive (an upgrade) or
  the open found nothing to reconcile (no agent adopted or cleaned up, no
  detached start reconnected, no Shim lost, no call left open).
  Without `host_posture` nothing is recorded or read, and adoption is
  unchanged.
- **Notices are optional.** Pass `Some(&sink)` (a
  [`DiagnosticSink`](#the-diagnostic-sink)) to get the same `[hekma] `
  progress lines `serve` prints at shutdown; pass `None` for return values
  only.

```rust
let outcomes = engine.blocking().shutdown(Duration::from_secs(5), None);
for outcome in &outcomes {
    println!("{outcome}");
}
drop(engine); // now the kill-on-drop teardown finds nothing left to kill
```

A drain stops every live row this engine can see — adopted detached rows
included, exactly the rows `serve` drains. The detached-survival contract
(the [host duty](#the-detached-start-host-duty) above) governs the other
case: what happens when an engine dies **without** a drain, such as a crash
— the next engine adopts the survivors.

## The quickstart example

A complete, runnable host lives at
[`crates/hekma-engine/examples/embedding-quickstart.rs`](https://github.com/Ktesio/hekma/blob/main/crates/hekma-engine/examples/embedding-quickstart.rs).
Run it from the repository root:

```bash
cargo run -p hekma-engine --example embedding-quickstart
```

It is deliberately dependency-free — no `hekma`, no test fixtures, no helper
crates, not even `tempfile` — so it shows exactly what a host depends on. The
seven legs, matching the numbered steps in the file:

1. **Open**: a scratch state root (a per-process directory under the OS temp
   dir, cleaned up best-effort at the end) and `Engine::open(Some(root))`
   with the blocking facade.
2. **Register** a manifest adapter: the example writes a minimal
   `contract_version = "1.0.0"` `adapter.toml` (see
   [the manifest reference](manifest.md) and the
   [Adapter Contract](adapter-contract.md)) whose `[lifecycle.start]` command
   re-executes the example binary itself as a stand-in agent — a real host
   points that field at its own agent executable. (The engine's built-in
   kinds, such as `hermes`, register with `AdapterRef::Native` instead.)
3. **Configure** one budget key — `budget.tokens.cumulative = 100000` — and
   assert the `effective_config` read-back (value and provenance layer).
4. **Subscribe** before starting, so the transition events are observable.
5. **Start**: the engine spawns the manifest's `[lifecycle.start]` command
   and reaches `running` before the call returns.
6. **Observe**: drain the committed events (`Lagged` resyncs at the tail and
   keeps draining), then assert `instance_status` is `running` and the
   `fleet` row carries the configured budget ceiling.
7. **Stop** with a five-second graceful window, then remove the scratch root
   (best-effort). With a whole fleet to wind down, `shutdown` runs the same
   ladder for every live agent in one call — see
   [the shutdown contract](#shutdown-the-embedder-contract) above.

CI compiles the example on all three OS legs and **runs** it hermetically on
ubuntu on every push — the quickstart cannot silently rot.

## The boundary is the guarantee

What a host can reach is enforced by the compiler, not by convention: the
engine's private modules are Rust-private, so **if you cannot name it, you
cannot call it** — a host compiles against exactly the same public API `hekma`
does. Four instruments keep that statement honest:

- **The dependency-shape gate** — CI's `boundary` job allowlists the internal
  edges of the shipped CLI's graph (`cargo tree`), so `hekma` cannot quietly grow
  a dependency on anything but the engine, the adapter-contract types, and the
  built-in hermes adapter; a future internal crate fails the gate
  automatically ([the workflow](https://github.com/Ktesio/hekma/blob/main/.github/workflows/ci.yml)).
- **The facade audits** — the embed-clean suites prove `hekma` consumes only the
  blocking facade (no async APIs, no runtime of its own) and that every async
  method has a blocking counterpart, with no TTY, prompt, or global-state
  escapes.
- **The library-alone flow proof** — a host test drives the full
  register → configure → cap → start → breach → pause → stop journey through
  the facade alone and shares its assertions with the CLI suite, proving the
  library path and the CLI path behave identically
  ([the host test](https://github.com/Ktesio/hekma/blob/main/crates/hekma-engine/tests/uj3_library_host.rs)).
- **The dependency-audit checkpoint** — when reviewing or
  bumping HTTP-stack dependencies (`hyper`/`hyper-util`/`reqwest`-family, and
  the TLS leg `hyper-rustls`/`rustls`/`tokio-rustls`/`webpki-roots`),
  check the tracing exposure: `hyper-util` links `tracing`, and its
  connection-pool events would carry the upstream host:port and timing IF a
  global `tracing-subscriber` were ever installed. The engine ships NO
  subscriber (events are no-ops) and hyper's own tracing feature is OFF, so
  today nothing is emitted; the exposure never carries the `Authorization`
  header, body, or key. The new TLS crates keep the same silence by
  configuration: hyper-rustls's `logging` feature is OFF (no tracing surface
  linked), rustls logs only through the `log` facade at debug/trace levels —
  and the engine installs no logger, so those calls are no-ops. The checkpoint: any future story that installs a
  global DEBUG/TRACE subscriber must re-audit what the HTTP **and TLS** stacks
  log at
  that level before it ships (a model-call endpoint is operator-sensitive
  context, even without credentials).
- **The semver gate** — CI diffs both public crates' surfaces against their
  freeze baselines, so a breaking change cannot land unnoticed.

## Availability

**Published (2026-12-13, with Hekma v0.13.0):** `hekma-engine` 0.13.0
and `hekma-host` 0.2.0 (the Service Host the `hekma` CLI depends on) are
live on [crates.io](https://crates.io), beside `hekma-adapter-api` 0.3.0
and `hekma-adapters-hermes` 0.3.0 (published 2026-12-12 with v0.12.0 and
unchanged since). Earlier published lines: `hekma-engine` 0.4.0
(2026-09-18), 0.7.0 (with v0.11.0) and 0.12.0 (with v0.12.0), `hekma-host`
0.1.0 (with v0.12.0), `hekma-adapter-api` and `hekma-adapters-hermes` 0.2.0
(2026-09-18) — the renamed line continuing
the pre-rename `ktesio-*` history (ktesio-engine 0.1.0–0.3.0,
ktesio-adapter-api 0.1.0, ktesio-adapters-hermes 0.1.0; first release
v0.7.0, 2026-09-09). The old names each carry ONE final deprecation-shim
version (ktesio-engine 0.3.1, ktesio-adapter-api 0.1.1,
ktesio-adapters-hermes 0.1.1) that re-exports their hekma-* successors and
will never publish again. The crates are open source under the Apache
License 2.0 (free for commercial use; the explicit patent grant is part of
the license).

The publish runbook's history is retained in
[the release process](release-process.md) decision log.
