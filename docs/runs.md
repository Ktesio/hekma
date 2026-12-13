---
title: "Runs, Control Depth, ps and top"
description: "Every agent workload as a Run with an id, labels, a status and a Control Depth: supervised Runs, child Runs, hekma label, hekma ps, Selectors on the lifecycle verbs and hekma budget shipped in 0.12.0; and hekma top, a live view with actions that ask first, shipped in 0.13.0."
---

# Runs, Control Depth, ps and top

> **New in 0.12.0.** Runs for supervised agents, child Runs, labels from configuration, `hekma run`, `hekma label`, `hekma ps`, Selectors on the lifecycle verbs and `hekma budget` shipped in 0.12.0, and so did Runs Hekma did not start, at depth `wire` and through [announce](announce.md). [`hekma top`](top.md), a live view of the Runs with action keys that ask first, is new in 0.13.0. See [Status and roadmap](https://hekma.ktesio.dev/docs/status/#roadmap).

> This page mirrors [hekma.ktesio.dev/docs/runs/](https://hekma.ktesio.dev/docs/runs/), where it is kept current.

With a dozen agents on a laptop, you want one list of those that need you. With CrewAI or LangGraph flows in production, you want the flows that broke a limit, and one command for all of them. Hekma makes the **Run** the one thing every listing and verb acts on.

## What works

**Every supervised start is a Run.** `hekma agent start` creates a Run with a run id such as `run_01JZ6Q9G3S8V2X7K4M1N5P0R2T` (`run_` and a ULID, so ids sort by creation time), depth `supervised`, and the Run Status `active`. An agent whose model calls do not pass through Hekma's [metering proxy](metering-proxy.md) (a `self-reported` adapter) shows as `supervised (no wire)`. Ids recorded by older versions (`run-…`) stay valid.

<a id="wire-runs"></a>**Runs for clients Hekma did not start (depth `wire`).** Every call through the [metering proxy](metering-proxy.md) is charged to a Run, even when Hekma did not start the client:

- **A binding's Run.** A call on an [endpoint binding](metering-proxy.md#endpoint-bindings) with labels is charged to that binding's Run, created on its first call and listed as `binding <name>`. It carries the binding's labels, so Policies select it, and it ends with cause `binding-removed` when the binding is deleted.
- **The unattributed Run.** A call that no Run Key, Run route or labelled binding claims is charged to the one **unattributed** Run, listed as `unattributed`. It is metered and budgetable like any other Run, so an unidentified client still counts.
- **Child and split Runs.** An `x-hekma-run: <id>` hint names a child Run beneath a Run Key's or a supervised agent's Run, or splits a labelled binding into one top-level Run per id, so each split Run gets its own per-run budget. Beneath the unattributed Run a hint is ignored. A hint's `x-hekma-labels` become the new Run's Caller labels. A hint creates no Run once its parent has 1,000 open children, its binding 1,000 open announced or split Runs, or the Run's whole tree 1,000 open Runs, counting those you or a Host opened; past any of these caps, calls stay on the parent.
- **`block` works for all of them.** Usage enforces through the same Policies and budgets, and `block` refuses a Run's calls while it or any Run above it holds a latched breach. A latched `pause` holds their calls and a latched `stop` refuses them, until the ceiling is raised or reset; see [hold, release, reroute and reject](metering-proxy.md#hold-release-reroute-and-reject).
- **Pricing.** A wire Run has no configured model, so each call is priced at the matching Policy's flat Rate, else at the default Policy's Rate table entry for the model the call reported. A call with neither is unpriced, and a Cost Cap then raises `unpriced-model`. Cumulative ceilings bind an agent, which a wire Run does not have, so only its per-run ceilings and those of the Runs above it apply.

<a id="announce"></a>**Announced Runs and Leases.** A client can [announce](announce.md) an identity: `x-hekma-announce` on a proxied call, or `POST /v0/runs/announce` under a binding's announce credential. Its Run is created once, with a Run Key and refresh credential shown once, and later announces of the open identity renew it without issuing anything. A Run discovered on the wire and announced later under the same identity stays one Run, moving to depth `announced`. An announced Run holds a **Lease** (60 seconds), renewed by every call attributed to it and by `POST /v0/runs/{id}/heartbeat`.

<a id="observed"></a>**Runs known from their telemetry (depth `observed`).** A client that only exports OpenTelemetry posts its token counts to the Service Host's [`/v1/metrics`](telemetry.md#inbound-telemetry-v1metrics) under a binding's announce credential, naming its identity in `hekma.run.external_id`. Its Run is created at depth `observed` (or renewed, if the identity is already a Run), with a Lease and no Run Key. Its usage is the increase in its cumulative counts, recorded as `telemetry-reported` and always **estimated**, and it counts toward the Run's budgets: `warn` fires, while a Policy's `block`, `pause` or `stop` acts as `warn` with the `depth-fallback` Anomaly, because an observed Run has no wire path and no process. At this depth `hold`, `reject` and `reroute --via` fail fast unless the Run holds an active Run Key or a Run beneath it reaches the proxy, `release` and `reroute --off` only clear what is stored, and the lifecycle verbs fail fast. A Run whose calls pass through the metering proxy keeps per-call metering; its telemetry is skipped, never added.

<a id="silent"></a>**Quiet Runs go `silent`, then end.** A Run whose Lease lapses, or a Run that holds none and has had no traffic for 15 minutes, is marked `silent`: one `status-changed` event (cause `lease-expired` for a lapsed Lease, `idle` for a Run that holds none), the `going-silent` Anomaly (which names when the Run will end), and `hekma ps` lists it. Silence never stops anything: its next call is served, and its next call or heartbeat brings it back to `active` and clears the Anomaly. A Run silent for 60 minutes ends with cause `silent-window`, its keys revoked at once; its identity's next call or announce creates a new Run. This includes a binding's Run and the unattributed Run. A Run that ends this way takes every Run beneath it ([when a Run ends](#parent-runs)), so the sweep spares a Run while one beneath it is busy, held or paused ([a Run with work beneath it](announce.md#kept-runs)). Only wire Runs are marked silent for inactivity by default: a supervised agent's Run is never swept (its process is its heartbeat), and a child Run you opened is not swept by default (it ends when it is closed, or when any Run above it ends); with `hekma run sweep --scope wire-and-children` it goes silent after the idle window without a call or heartbeat, counted from when it was opened (or from the schema-20 upgrade, for a Run open then). A Run held or paused, by an Operator's hold or pause or by a breach latched under `pause`, on it or on a Run above it, is never swept (beneath a hold or a breach's `pause`, a Run that can never reach the proxy is swept as usual); once released it is swept again from a fresh idle window ([held Runs](announce.md#held-runs)). The two windows and the scope are [Operator settings](announce.md#sweep-settings). `hekma run show` prints a Run's LEASE, LAST SEEN (for a Run open at the schema-20 upgrade, the upgrade's time until its next call or heartbeat) and, when it is silent, ENDS; Run documents carry `lease_expires_at`, `last_activity_at` and `silent_ends_at`.

**A crash relaunch keeps the Run.** When the Restart Policy relaunches a crashed agent, the run id stays the same, so per-run Token Budgets and Cost Caps keep counting from before the crash, a breach already recorded for the Run does not fire again, and a per-run `block` fence stays up. A `pause` or `stop` the Run had already fired on a breach is applied again to the relaunched agent, so an agent that crashes while paused by a breach comes back paused. Only `start` (by you or a Host) opens a new Run. Before this release a relaunch started a fresh Run with a fresh per-run budget.

**Run Status follows the agent.** A Run is `active` while its agent is starting, running or stopping, `held` while it is paused and `ended` once it stops. A crash marks it with the `failed` Anomaly; the Anomaly clears when the relaunch is running again, and if the Restart Policy gives up (or the relaunch never runs because the command that planned it exited) the Run ends with it. A Token Budget or Cost Cap breach marks its Run with the `breach` Anomaly, whatever the Breach Action. After a host that ran with `--no-handoff` crashes, the next host stops the agents it left running and their Runs end with cause `engine-crash` ([after a crash](hosting.md#agents-in-their-own-shim-a-preview)). An agent in its own Shim whose process tree reaches a provider host directly while key custody is on gets the `bypass` Anomaly ([bypass detection](run-keys.md#bypass-detection-preview)).

**Labels from configuration.** Set `labels.<key>` on an agent and its Runs carry the label as a *bound* label:

```bash
hekma agent config set my-agent labels.team payments
```

Keys start with a lowercase letter and use `a-z`, `0-9`, `_`, `.` and `-` (at most 63 characters); values are 1 to 128 letters, digits or `_ . : / @ + -`, and never a `secret:` reference. Labels merge per key across configuration layers, like any key. Setting a label with `hekma agent config set` while the agent runs updates its Run at once; a label in another layer applies at the next start. Use the `labels` key for labels every future Run of an agent should carry.

<a id="bound-labels"></a>**Bound labels on a Run (`hekma label`).** Bind a label to one Run, to an agent's open Run, or to every open Run a Selector matches:

```bash
hekma label set my-agent team=core
hekma label set run_01JZ6Q9G3S8V2X7K4M1N5P0R2T env=prod tier=gold --json
hekma label set --selector team=core,env=prod tier=gold --dry-run
hekma label remove --selector team=core tier --yes
```

A label set this way is bound to the Run and records its origin, `label-verb`. Per key it outranks the agent's `labels` configuration (origin `config`) and any label the Run set about itself, so a later `labels.*` write, a crash relaunch or a restart of Hekma never overwrites it. Labels belong to the Run: a relaunch keeps them, and a new `start` opens a new Run without them. `hekma label remove` takes back a label set this way; if the configuration binds the same key, its value returns in the same change. A label that comes from configuration is changed with `hekma agent config set` (or overridden on the Run with `hekma label set`), and a label the Run set about itself cannot be removed here. Removing an absent key changes nothing, and a Run that has ended is refused. Each change is one `labels-changed` Run event naming the bound labels before and after.

`--selector key=value[,key=value…]` matches every open Run carrying all those labels, bound or caller. When it matches more than one Run, the set is listed and you are asked to confirm; `--yes` skips the question, and without a terminal the command is refused unless `--yes` is given, so a script never hangs. `--dry-run` lists each Run's planned change and writes nothing. Each Run reports its own result (`labeled`, `unchanged`, `would label`, or why it was refused), a refusal does not stop the others, and the exit code is the first failure's: `3` no such Run, `4` refused by the Run's state or labels, `2` an invalid request. A Selector that matches no Run is a success with a note; one that matches more than 1000 Runs is refused. `--json` prints the one results document every set-taking verb shares, `{schema_version, verb, dry_run, matched, results}` with `verb` `label`. The same verb is on the [Control API](control-api.md#bound-labels) as `PATCH /v0/runs/{id}/labels`, and over a selected set as one `PATCH /v0/runs/labels`.

A Caller cannot set a key that is already bound: a caller label on a bound key is refused (`label-bound`).

**Child Runs.** A Host can open a child Run under an agent's Run for one unit of its own work, with its own ceilings:

```bash
hekma run open --parent my-agent --label task=review --token-budget 20000
hekma run show run_01JZ6Q9G3S8V2X7K4M1N5P0R2T
hekma run close run_01JZ6Q9G3S8V2X7K4M1N5P0R2T
```

`--parent` takes a run id or an agent name (meaning that agent's open Run). A child of a supervised agent is depth `announced` and runs inside that agent's process (opened while the agent is paused, it starts `held`). Its usage counts on itself and on every ancestor, and every ancestor's ceilings apply to it: a child's own ceiling breaching records a breach on the child, and its parent's breaching acts on the agent as configured. A child's own ceilings take the `warn` Breach Action by default. Its own `pause`, `stop` and `block` are accepted when the agent's calls pass through the metering proxy: they hold or refuse the child's calls there. With no wire path they are refused. Labels given at `open` are *caller* labels; `--external-id` makes a retried open return the same Run. Pausing or stopping the agent holds or ends its child Runs too, recording `parent-paused`, `parent-resumed`, `parent-stopped` or `parent-ended`. The pause holds every Run the agent started until the agent resumes, and releasing one is refused, naming the paused agent (whether the Run reaches the proxy by a wire path, only through its Run Key, or not at all). Closing a child, with the agent paused or not, ends every Run beneath it ([when a Run ends](#parent-runs)). The pause also parks their calls at the metering proxy until the agent resumes, whichever route or Run Key a call uses; so does a budget `pause` latched on the agent's own Run, until the agent it paused is resumed, or, where it could not pause the agent, until the ceiling changes. A drain lets the work in hand make its calls ([an agent's pause](metering-proxy.md#agent-pause)). Runs nest at most 8 levels; a parent that does not exist or has ended is refused with an error naming the cause. `--json` prints the Run as a document; the same operations are on the [Control API](control-api.md) at `/v0/runs`.

Usage reaches a child Run from Hosts embedding the engine, and through the [metering proxy](metering-proxy.md) from any call that presents the child's Run Key or names the child in `x-hekma-run`.

**`hekma ps` — the Runs that need you, newest first.** One exception-first listing over every Run in the state directory ([the command reference](commands.md#hekma-ps---selector-sel---all---limit-n---cursor-c---json)):

```bash
hekma ps
hekma ps --selector team=core,env=prod
hekma ps --all --limit 100
```

A Run is listed when it carries an **Anomaly** (an ended Run only within seven days of its end) or a `held`, `silent` or `stale` status; healthy open Runs are counted, not listed — in the table's title line (`▸ Runs  3 listed · 1 healthy open Run`) and in the count footer, which stays on stderr — and `--all` lists every Run inside that window. The window is the Run retention window: seven days unless you change it with `hekma run retention --runs <days>`. Past it, an ended Run is [compacted](#retention), and `hekma run show` answers its summary. Rows are ordered by run id, newest first — ULID ids encode creation time, so the order is the creation order — and the footer's next-page command (the same view, Selector and `--limit` plus the `--cursor` value, so the next page continues the same listing) pages without duplicates; a page that is exactly full and last prints no next page. A Run that changes status between two pages neither moves nor repeats, a Run deleted between pages is skipped, and one that starts matching below the cursor is not chased. Legacy `run-…` ids sort below every `run_…` id and therefore land last.

Each row carries, most important first (whole columns drop to fit a narrow terminal, a stderr note names them, and `--wide` shows them all; see [Tables](output.md#tables)), the CONTROL depth (`supervised (no wire)` for an agent whose model calls skip the metering proxy), the Run Status, the Anomalies with each latched Breach Action (`breach[block]` — a fenced agent never reads as merely healthy) and the hosts of a bypass (`bypass[api.openai.com]`), a BUDGET [meter](output.md#budget-meter) of the tightest resolved limit, the labels (a caller label is suffixed), the Run's subtree usage, and its headroom against the **resolved** limits — naming the Policy that set them, with the cumulative token headroom on process-owning rows and no dollar figure where no Rate prices one. The RUN column shows the agent's name on process-owning rows and the run id on child Runs. `--json` carries every figure whole: each row's labels with source and origin, its latches, its resolved limits with each limit's source, the effective Breach Action after the depth fallback, and the `kept_on_pause` marker where the breach-default upgrade holds an agent on `pause`.

`--selector` matches bound and caller labels alike in either view, and a listing pages past the 1000-Run cap the label verb carries (a listing never loads the whole Run set). `--limit` defaults to 50 and serves at most 1000 (`0` means the maximum; above the cap it clamps with a note). A read-only read: `hekma ps` opens the state database read-only, never starts a host, creates nothing, and exits `0` with a note when nothing needs attention (the footer's counts still print). Exit `2` is an invalid selector, cursor or limit; `1` a store failure.

<a id="verbs-at-scale"></a>**Verbs at scale: Selectors on the lifecycle verbs.** `hekma agent stop`, `pause`, `resume` and `drain`, and `hekma run close`, take an agent, a run id, or `--selector`:

```bash
hekma agent pause run_01JZ6Q9G3S8V2X7K4M1N5P0R2T
hekma agent stop --selector team=core --dry-run
hekma agent stop --selector team=core --yes --json
hekma run close --selector task=review --yes
```

On the Run that owns an agent's supervised process, the verb is the agent's own: the same stop ladder, the same drain bound, the same notes (pausing a run id pauses its agent, and the Run goes `held`). On a Run that owns no process and has a wire path (a child Run whose parent has one, a binding's Run, an announced client; a child of a self-reported agent has none), the verb acts on its model calls: `pause` holds them, `resume` releases them, and `stop` and `drain` refuse them and end the Run, with every Run beneath it. The note says so (a Selector's row says `its model calls`, and `--json` carries `acts_on: "calls"`), and calls already sent complete. A Run with no wire path whose calls reach the proxy only through its Run Key, or that of a Run beneath it (opened with `hekma run open --print-key`), is refused, exit 4, and the refusal names the command that acts on those calls: `hekma hold`, `hekma release` or `hekma reject` (the refusal also names `hekma run close`, which ends the Run, for all four verbs, and for `stop` and `drain` adds that a reject does not). On `resume`, a `held` Run that nothing above holds is told to `hekma release` it (a Run above that really holds it is named instead), whether or not its key has since been revoked. A Run whose calls reach the proxy by no way at all, with no Run beneath it that does (an `observed` Run known only from its telemetry, a Run whose key was revoked, a Run opened without a key), is refused with the reason that there is nothing to hold or refuse. The Run's end cause is `stopped` or `drained`; `closed` stays the cause of a `run close`, a client closing its own Run included. A Run beneath that ends with it reads `parent-ended`, a Selector's match included when the act above reached it first. An agent's own stop or drain records how its process went down instead (such as `stop-graceful` or `drain-stopped`), so `stopped` and `drained` are the causes of Runs with no process. When a Selector's `stop` or `drain` matches a Run and one beneath it, the lower one is answered `stopped` or `drained` even if the act above ended it first. Any other Run answers from the verb table below, naming its depth. A Run is never skipped silently: every Run the Selector matched gets its own result (`stopped`, `paused`, `would-stop`, or `refused` with the reason), a refusal never stops the others, and the exit code is the first failure's class with the count in its message. The set is listed and confirmed as for `hekma label`: only when it holds more than one Run, only on a terminal (a pipe is refused unless `--yes` is given, and stdin is never read). `--dry-run` plans each Run from its status and depth, writes nothing and starts no Service Host. `--json` prints the shared results document. `start` and `send` take no Selector: a Selector matches open Runs, so there is nothing to start, and `send` carries text to one agent's input.

A Selector act runs on exactly the set you saw: the CLI asks the Service Host to select the Runs (`POST /v0/runs/select`), which answers with a **set token**, and acts with one call that carries it. A Run that ended between the selection and the act is that Run's `run-ended` refusal; the rest act. Slow verbs run their windows one after another, so a set's worst case is the sum of its windows; the CLI waits at most 10 seconds plus each Run's bound (capped at 10 minutes) and then says it stopped waiting while the acts may still be committing.

<a id="run-limits"></a>**Limits on a Run (`hekma budget`).** `hekma budget show` reads a Run's limits: each ceiling with where it comes from (`run`, `instance`, `policy:<name>`, `default`), its usage, the headroom, the Breach Action and any latched breach. `hekma budget set` writes limits on the Run itself:

```bash
hekma budget show my-agent
hekma budget set my-agent --tokens-per-run 500000
hekma budget set run_01JZ6Q9G3S8V2X7K4M1N5P0R2T --dollars-per-run 3.00 --breach-action pause
hekma budget set --selector team=core --clear tokens-per-run --yes
```

A limit set on a Run outranks the agent's `budget.*` configuration and every Policy for that limit. It **belongs to the Run**, like a label set with `hekma label`: a crash relaunch keeps it, it ends with the Run, and a new `start` opens a new Run without it, so every result says it is Run-scoped (`run_scoped` and a note in `--json`). For limits every future Run should carry, set the agent's `budget.*` configuration or a [Policy](policies.md). Cumulative ceilings go on an agent's own Run only (they count the agent's lifetime usage); a child Run takes per-run ceilings. A raised ceiling above the usage re-arms its breach at once and lifts a matching `block` fence; one lowered to or below the usage breaches at once and applies the Breach Action, with no wait for the next model call. Before such a lowering the CLI shows each Run that would breach and what the Breach Action does to its next call, and asks `Continue? [y/N]` on a terminal (`--yes` skips the question; a script with no terminal gets the warning on stderr and goes ahead; see [`hekma budget`](commands.md)). `--clear` hands a limit back to the next layer, which may raise or lower it. A limit a Caller sets is kept apart and applies only while it is tighter than the one the Operator, the Host or a Policy sets. Each change is one `limits-changed` Run event naming the Run's limits before and after. Over a Selector, `set` confirms like every set-taking verb; `show` with a Selector, or with no target, lists Runs as `hekma ps --all` does and pages with `--limit` and `--cursor`.

<a id="run-keys"></a>**Every Run has a Run Key.** Each supervised launch gets its own [Run Key](run-keys.md) in `HEKMA_RUN_KEY`, and a child Run opened over the Control API gets its own Run Key and refresh credential once. A Run Key acts as its Run's Caller: it may open child Runs beneath its Run, close them and tighten their limits, and nothing else. Keys are stored as hashes, revoked when their process exits, when their Run ends, or with `hekma run revoke-keys`; `hekma run keys` lists them by token id. A used refresh credential presented again raises the `credential-reuse` Anomaly.

<a id="reconciliation"></a>**Confirmed usage beside the estimate (reconciliation).** Every figure Hekma counts is labelled `estimated`. When the provider's invoice or your own gateway confirms a Run's usage, submit it with `hekma run reconcile <run-id> --input N --output N [--cached N] [--dollars D] [--source provider|host] [--ref ID]` or `POST /v0/runs/{id}/reconciliation`.

- **What a submission states.** The Run's confirmed totals for the Run and its descendants, the same scope as Hekma's figure for that Run.
- **Nothing is overwritten.** Submissions are stored beside the estimated figures and never replace them. The newest submission is the Run's `reconciled` figure.
- **Where it shows.** `hekma run show` and the Run document carry both figures, each labelled, with the drift between them (reconciled − estimated) per dimension. There is no dollar drift unless you submitted a confirmed cost: Hekma never derives a reconciled dollar figure from its own Rate. The cost drift appears whenever the newest submission carries a cost, even for a Run Hekma estimated no cost for.
- **Retries.** A retry with the same reference and figures changes nothing, and the same reference with different figures is refused. Without `--ref`, the CLI builds the reference from everything a retry is compared on (the figures, `--source` and `--note`), so an identical re-run is a replay and a changed note or source is a new submission.
- **Who may submit.** Only the Operator or a Host. A Run's own Caller cannot attest its own usage. The Control API has one Operator credential and no separate Host credential, so every submission through it or the CLI is recorded `submitted_by: "operator"`; `submitted_by: "host"` appears only when an embedding application submits as the Host.
- **Compacted Runs.** A Run [compacted](#retention) after its retention window can no longer be reconciled: a new reference is refused with code `run-compacted`, while a retry of a stored submission still replays. Submissions it already holds are kept, and `GET /v0/runs/{id}/reconciliation` still lists them.
- **Budgets keep acting on the estimated figures.**
- **Events.** Each accepted submission is one `reconciled` Run event.

<a id="retention"></a>**Retention and compaction.** An ended Run keeps its full detail for the **Run retention window**, seven days unless you change it. Past the window it is **compacted**: Hekma keeps its run id, usage totals (input, output and cached tokens and the estimated cost, its descendants included, or no cost when the Run was unpriced), labels with their sources, its reconciliation submissions, end cause, Control Depth and when it was created, ended and compacted, and deletes the rest of its detail (limits, latches, dispositions, credentials and its own usage rollup). A Run is unpriced when it had no cost and resolved no Rate: compacted, it shows `—` for its dollars, as it did while live, and its JSON `cost_micros` is `null`; a priced Run with no cost keeps a true `$0.00`. A live Run document still carries `cost_micros: 0` for an unpriced Run (its `policy.rate` tells the two apart); only the compacted summary uses `null`. A summary compacted before schema 31 did not record this: one with a cost is priced, and one with a zero cost keeps `$0.00` with a line saying it may be an unpriced Run (`pricing_known: false` in JSON). The same happens when a Run's stored Policy resolution cannot be read at compaction; the pass names those Runs in its diagnostic and carries on. A compacted Run no longer appears in `hekma ps`; `hekma run show <run-id>` and `GET /v0/runs/{id}` (as `410 run-compacted`, the summary in the body) answer its summary. Its usage still counts on every ancestor, its usage records and events stay, and a Run with an open descendant waits until the last one ends. The Service Host compacts when it starts and then about once a day while it is awake, in batches of at most 250 Runs; the engine does the same wherever it owns the state, with or without the metering proxy. A window you change waits for the next pass (the listing follows it at once). The calls store has its own window (also seven days): Hekma starts a new per-call record file at the first write after each UTC day begins (an in-flight call moves with it) and deletes a file whole once it is past the window, never one that still holds a call in flight. Read or change both windows with [`hekma run retention`](commands.md#hekma-run-retention---runs-days---calls-days---json) or [`GET`/`PUT /v0/retention`](control-api.md#retention).

## What is coming

A **Run** is one unit of agent work with a stable run id, a Control Depth, labels, budgets and a Run Status, whether or not Hekma started its process: a supervised agent, a child Run inside a Host or framework flow, or a client Hekma found.

| Part | Stage |
|---|---|
| Runs for supervised agents, run ids, labels from configuration, parent and child Runs, `hekma label` with `--selector`, `--dry-run` and `--yes` | 0.12.0 |
| `hekma ps`, Selectors on listings | 0.12.0 |
| Run Keys: a key per launch, child Run credentials, refresh, revocation | 0.12.0 |
| Selectors, `--dry-run` and `--yes` on `stop`, `pause`, `resume`, `drain` and `run close`; `hekma budget` | 0.12.0 |
| Hold, release, reroute and reject, one Run or a set (`hekma hold`, `release`, `reroute`, `reject`) | 0.12.0 |
| `hekma top`: the board, burn rate, events, tabs and the Run detail ([hekma top](top.md)) | 0.13.0 |
| `hekma top` action keys (pause, stop, hold, a limit, labels; each asks first with the host's plan) and `--host` for a remote host | 0.13.0 |
| Attach in `hekma top`: an agent's live input and output | Planned |
| Runs Hekma did not start at depth `wire`: binding Runs, split and child Runs, the unattributed Run | 0.12.0 |
| Runs Hekma did not start at depths `announced` and `observed`: announce, Leases, `silent` | 0.12.0 |
| Inbound OTLP: `observed` Runs from their own telemetry | 0.12.0 |
| CrewAI and LangGraph helpers | Planned |

**Control Depth** says how far Hekma controls a Run, on a ladder where each rung includes the one below: `observed` (known from telemetry or an announcement only) < `wire` (its model calls pass through the **Metering Proxy**) < `announced` (wire, plus the Run declared itself and keeps a **Lease**, its claim to be alive) < `supervised` (Hekma owns the process). A Run keeps its id when its depth changes. A supervised agent whose calls skip the proxy shows as `supervised (no wire)`.

Which verbs work depends on the depth; “no” means the verb fails at once with an error naming the depth. This table is pinned by a conformance fixture, cell by cell, as each one ships.

| Verb | `observed` | `wire` | `announced` | `supervised` |
|---|---|---|---|---|
| List, usage | estimated, from telemetry | per call | per call | per call, plus process state |
| `logs` | no | per call | per call | process output, per call |
| Budgets with `warn` | from telemetry | yes | yes | yes |
| `pause` / `resume` | no | holds its calls | holds its calls | pauses the process |
| `stop` | no | rejects its calls | rejects its calls, ends the Lease | stops the process |
| Heartbeat (`POST /v0/runs/{id}/heartbeat`) | renews the Lease | grants and renews a Lease | renews the Lease; a child opened with `hekma run open` holds none, and a heartbeat on it records activity only | its process is its heartbeat |
| `send`, `attach` | no | no | no | as the adapter declares |
| hold, release, reroute, reject | `hold`, `reject` and `reroute --via` fail unless it holds an active Run Key (an endpoint announce, before its first call) or a Run beneath it reaches the proxy; `release` and `reroute --off` only clear what is stored | yes | yes | yes |

The `pause`, `resume` and `stop` cells that hold or reject a Run's calls (`drain` is served where `stop` is) are for a Run with a wire path; a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key is refused them, naming `hekma hold`, `release` or `reject`, which the last row serves. For a Run with no wire path (`supervised (no wire)`, or a child opened inside such an agent) the hold, release, reroute and reject are qualified: they act on the calls made through the metering proxy with the Run's Run Key, not on calls the agent sends straight to its provider, and a Run that reaches the proxy by none of a wire path, a Lease or an active Run Key (nor does any Run beneath it; the Lease an `observed` Run holds does not count) is refused for `hold`, `reject` and `reroute --via` ([the metering proxy](metering-proxy.md#hold-release-reroute-and-reject)).

`hekma run show --json` also carries the Run's resolved [Policy](policies.md)
limits — each with its source (the Run, the agent's configuration, a Policy
by name, or the default Policy) — plus the `depth-fallback` and
`unpriced-model` Anomalies a Policy can raise.

**Run Status** is `active`, `held`, `silent` (no recent heartbeat or traffic), `stale` (its machine is unreachable) or `ended`. An **Anomaly** is a condition Hekma makes loud, such as a budget breach; `silent` is a status, listed the same way. Neither acts on a Run, and no Run is stopped for running long: only a verb you run or a [Policy](policies.md) you configure acts on one.

## How it works

**Labels** are `key=value` pairs that record their source. Bound labels come from you or your Host: an agent's `labels` config key and `hekma label`, a [Run Key](run-keys.md), or a Metering Proxy endpoint. Caller labels come from the agent or framework itself (a **Caller**). A Caller cannot set a bound key, and only bound labels select Policies, so an agent cannot label its way into looser limits.

<a id="parent-runs"></a>**Parent Runs.** Runs are flat unless one names a parent. An Operator's hold, reject or reroute on a Run, and a breach's `block` (or a latched `pause` or `stop` on a Run that owns no process), reach every open Run beneath it. A hold also sets those that can reach the metering proxy `held`, and the sweep spares them until the release (see [held Runs](announce.md#held-runs)). Pausing, resuming or stopping the Run that owns a supervised process pauses, resumes or ends every open child Run inside it (`parent-paused`, `parent-resumed`, `parent-stopped`).

**When a Run ends, every Run beneath it ends too.** It does not matter what ended it (`hekma run close`, `stop` or `drain`, its binding removed, the sweep's silent window, its agent stopping) or how the Run beneath was created (opened with `hekma run open` or `POST /v0/runs`, named by an `x-hekma-run` hint, or [announced](announce.md)). Close a "review PR 42" Run and its "tests" and "lint" Runs end with it. Their Run Keys and refresh credentials are revoked in the same write, calls the proxy was holding for them are refused and never forwarded, and calls already sent complete. The cause is `parent-ended` (`parent-stopped` when an agent's stop ends them). A binding's split Runs and the Runs announced beneath it are top-level, not children. Other verbs (a label, a limit) act on one Run; use a Selector to act on several.

A **Selector** (`key=value,…`) names a set of Runs on any listing or verb, as it already does for `hekma label`, `hekma ps`, `hekma budget` and the lifecycle verbs. When it matches more than one Run on a verb, the verb shows the set and asks you to confirm (`--yes` skips this); `--dry-run` only shows it. Listing Selectors page past the 1000-Run cap the verbs keep.

**`hekma top`** shows each Run's status, depth, burn rate and budget left, live ([hekma top](top.md), since 0.13.0). Its keys pause, stop, hold, raise a limit and edit labels, and anything that ends, parks or breaches a Run asks first with the host's plan, at least as strictly as the matching command; `--host` watches a remote `hekma serve`. Planned: attach, an agent's live input and output, which waits on the decision to serve raw output over the Control API.

Every filter, Selector and page parameter of `hekma ps` has a [Control API](https://hekma.ktesio.dev/docs/control-api/) equivalent — `GET /v0/runs?selector=&view=&limit=&cursor=` — so teams can work from scripts and their own observability stack. The goal is that listing stays fast from thousands to millions of Runs.

## Open questions

- The Control API stays at version 0 until a second Host validates it; whether another milestone can make it stable is undecided, so expect the Run routes to change.

## Read next

- [Policies](policies.md): standing limits for every Run a Selector matches.
- [Run Keys](run-keys.md): giving each Run an identity on the wire.
- [Attach and wire control](attach.md): bringing in Runs Hekma did not start.
