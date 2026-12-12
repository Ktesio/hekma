# Hekma terminal experience: design and plan

12 December 2026. Based on origin/main `1cd91c81` (v0.12.0) and on real output captured from the v0.12.0 release binary. This note is the design and phase plan behind the goal intent `int-enj9yb`. The rulings that bind it are the decisions D1 to D14 listed at the end, each tagged `hekma-terminal`; where this note and a decision differ, the decision wins. The mockups below are sketches with example values, not output of a build.

---

## Why it looks boring today (facts)

1. **State words are never coloured.** `ui::status_label` (ui.rs:73) only knows words left over from an old skills manager (`installed`, `missing`, `orphaned`…). `running`, `paused`, `held` and `failed` all print plain.
2. **Every cell gets clipped.** Columns shrink until ids, kinds and headers end in `…` (`echo-lo…`, `run_01M9NG7T5E…`, `Budget (tok,…`).
3. **A 280-character note repeats** after `agent list`, even after `--json`.
4. **Errors are one long line.** The miette codes that exist (`hekma::agent::not_found`) are never shown.
5. **Verb feedback is a bare word.** `agent start` prints `✓ Started …`, then `running` on its own line.
6. **Help is hard to reach.** `agent send --help` errors, and top-level help is one flat list.
7. **There is no live view.** No `watch`, no `top`, no `events`, although `/v0/events` (SSE), `/v0/runs` and `/v0/fleet` already exist. Story 21.7 / FR-57 (`int-rbm9yv`) already names `hekma top`, but it is still in the backlog.

---

## Suggestions

1. **Fix colour first.** Rewriting one function (`status_label` matching the first word) removes most of the "boring" without changing any text, so no tests churn. It ships first.
2. **Colour means state, and nothing else.** Green is running, amber is paused/held or past 80%, red is failed, over a limit or an anomaly. Cyan marks things you can type. Dim is for structure. Every state also gets a mark (`● running`, `‖ held`, `■ stopped`, `○ registered`, `▴ anomaly`), so colour is never the only signal. Every mark has an ASCII twin.
3. **Default to the terminal's own 16 colours, with the brand shades opt-in** (`HEKMA_THEME=brand`). The site's neon green and amber fail contrast on light terminals, and macOS Terminal's default profile is light.
4. **One budget meter everywhere** (`██████░░░░│   56%`, past the tick when over): tables, `show`, `budget show` and `top`. The engine decides which limit is tightest; the CLI only draws it.
5. **Tables drop whole low-priority columns instead of clipping cells.** `--wide` shows everything. Below a floor width they switch to a card layout. Piped output stays 80 columns wide.
6. **Cut the noise.** At most one conditional usage note, nothing printed after `--json`, and one dim "next:" hint on a TTY only.
7. **Structured errors:** `error`, `why`, `fix`, and `code · exit N`, rendered by hand from the existing miette data. Drop miette's unused `fancy` feature, which already ships dependencies that are never used.
8. **New read commands:**
   - `hekma status` (host, proxy, fleet, Runs that need you);
   - `hekma why <agent|run>` (why it is paused, held or ended, and the command that undoes it);
   - `hekma events` (a plain live tail of the SSE stream);
   - `hekma doctor`;
   - later, `calls summary` and `agent usage --since`.
9. **`hekma top`: the live fleet board in the terminal.** It matches the site's "YOUR FLEET" board: Runs/Fleet/Policies/Calls/Host tabs, the meters, a detail pane with budget, usage, events and log, and the control verbs.
   - **Phase 1 is read-only.** Actions come next, with the host's dry-run plan shown before anything that ends, parks or breaches a Run.
   - Attach (live agent I/O) waits for the AD-20 raw-output decision.
10. **Things not to do:**
    - touch `--json`, exit codes or the stdout/stderr split;
    - use emoji, animation in pipes or boxes around line-mode tables;
    - draw unbuilt features in the TUI;
    - start a Service Host just to look.

### What it would look like

`agent list`, today (real, 100 columns):
```
▸ Fleet (3 rows)
Name          Kind      State       Supervision  Restarts  Budget (tok,…  Usage (tok,…  Agent Home
────────────────────────────────────────────────────────────────────────────────────────────────────
demo          mock      registered  —            0         —              in 0 / out 0  /private/tm…
echo1         echo-lo…  running     session      0         run 1000/100…  in 0 / out …  /private/tm…
Fleet total: in 0 / out 0 · ≈ $0.00 (estimated)
• note: usage + budget are real TOKEN counts … (280 characters, every time)
```
After (sketch):
```
▸ Fleet  3 agents · 1 running · 2 registered

NAME    KIND       STATE         RESTARTS  BUDGET (tok, est. $)             USAGE (tok, est. $)
echo1   echo-loop  ● running            0  ░░░░░░░░░░│    0%  1000 left +3  in 0 / out 0 · $0.00
demo    mock       ○ registered         0  —                                in 0 / out 0
Fleet total: in 0 / out 0 · ≈ $0.00 (estimated)
```
Verbs, after:
```
$ hekma agent stop echo1
… stopping echo1 · 12 s of 30 s            (stderr, TTY only)
✓ echo1 stopped   ● running → ■ stopped   after 12 s
```
`hekma top`, 120×32 (sketch, example values):
```
┌─ hekma top ──────────────────────────────────────────────── host 127.0.0.1:59607 · hekma 0.13.0 · ● live · 14:02:07 ─┐
│ [1 RUNS]   2 Fleet   3 Policies   4 Calls   5 Host                       5 open Runs · 4 active · 1 held · 1 anomaly │
├─ YOUR FLEET · all open Runs · attention first ────────────────────────────────────────────────────── selector: none ─┤
│   RUN             KIND        CONTROL      STATUS     ANOMALIES       TOKENS (per run)    TOK/S, 60 s     LEFT (tok) │
│ ▸ research-a      —           announced    ● active   breach[warn]    ██████████│█ 104%   ▂▃▅▇▆▅▆▇  1.2k   over 8.0M │
│   docs-writer     opencode    supervised   ‖ held     —               ████░░░░░░│   38%                —        124M │
│   claims-b        —           announced    ● active   —               ███████░░░│   70%   ▁▂▂▃▂▂▃▂   310       60.0M │
│   pay-triage      hermes      supervised   ● active   —               ██████░░░░│   56%   ▃▄▃▅▄▄▅▄   840       88.0M │
├─ research-a ────────────────────────────────────────────────┬─ EVENTS · all Runs · newest first ─────────────────────┤
│ CONTROL    announced · custody off (no-held-key)            │ 14:02:05  usage_update   research-a                    │
│ STATUS     ● active · last seen 14:02:05                    │ 13:58:41  budget_breach  research-a  tokens/run · warn │
│ ANOMALY    ▴ breach[warn], still running                    │ 13:52:10  transition     docs-writer running → paused  │
│ POLICY     fleet-prod · env=prod · on breach warn           │ 13:41:10  run            research-a opened             │
│ tokens per run   ██████████│█ 104%   208M of 200M           │                                                        │
│ can do here   b budget · e labels · C close                 │                                                        │
│ not here      p pause · h hold · S stop  (no process, no wire path)                                                │
├─────────────────────────────────────────────────────────────┴────────────────────────────────────────────────────────┤
│ ↑↓ move · enter open · / selector · f find · s sort · x exceptions only · space mark · ? help · q quit               │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```
The 80×24 board, the 60-column card layout, the Run detail screen, every state (empty, no host, connecting, host lost, too small), the key map and the confirm dialogs are drawn and captured by the PRs that build them (phase 4), as real output in their evidence.

---

## Plan

### Architecture (settled unless noted)

**Line mode**
- Split `crates/hekma/src/ui.rs` into a `ui/` module: `color`, `palette`, `marks`, `status`, `meter`, `table`, `card`, `diag`, `hint`, `ticker`.
- Keep `console`. It already does truecolour and per-stream colour, so the palette needs no new crate.
- No table crate: neither candidate does priority-drop, and the current table layout in `ui.rs` has its own width tests (eight of the file's 14 tests).
- Render functions take a `ColorChoice` argument. Nothing toggles colour globally in tests, because `cargo test` runs threads in parallel.

**`hekma top`**
- A `crates/hekma/src/top/` module behind a default-on cargo feature `top`. It is synchronous ratatui, using **ratatui's own crossterm re-export** (no second crossterm, no `event-stream`). It uses threads and `mpsc`, and no OS `cfg`.
- It stays inside the embed-clean "no async in `crates/hekma`" audit and the boundary allowlist, so no rule edits are needed.
- The model, view and input layers are pure. They are tested with `TestBackend` snapshots, to keep the 95% coverage gate reachable.

**Data**
- With a host: `top` reads `/v0/runs`, `/v0/fleet` and `/v0/policies`, plus one `/v0/events` SSE stream on a thread. Each event marks a Run dirty, and dirty Runs are re-pulled at most 4 times a second, with a full re-pull every 2 s.
  - Instance-level transitions map to their process-owning Runs.
  - `policy` events never arrive under a Selector, so the Policies tab polls.
  - The SSE stream has a read timeout above the keep-alive, so a silent connection counts as "host lost".
- Without a host: one `Engine::open_read_only` handle, polled every 2 s. It never opens `state.db` directly.
- **`top` never starts a host on its own.** The first action asks: "This starts a Service Host on <state dir>. Continue? [y/N]". `--read-only` never starts one.
- If another process starts or stops a host, `top` notices `control.json` appear or disappear and switches source.

**Control verbs**
- One worker thread per in-flight action, with a visible queue, so a 30 s stop never blocks a pause.
- Every action is bound to a `run_id` snapshot, never a row index. Sorting freezes while a dialog is open. State is re-checked on `y`, and the action is re-planned if the state changed or the 10-minute set token expired.
- **Blast radius shown first:** "pauses agent X: 3 Runs".
- **Rule: anything that ends, parks or breaches a Run asks first.** That covers stop, reject, close, drain, a budget lowered below what has been used (even with action warn, the dialog states the effect for warn, pause and stop), and any verb hitting more than one Run or a whole process.
- Only `resume`, `release` and label edits act at once, and each leaves an undo line.
- Keys are never case-paired between a harmless and a destructive action, so caps lock can't turn sort into stop.

**Safety for screen shares**
- `top` refuses to start when stdin or stdout is not a TTY, or under `CI=true`.
- There is no `--reveal` path in `top`.
- `--read-only` hides the log pane, because agents print secrets.
- The terminal is restored on exit and on panic. A SIGTERM or SIGHUP can still leave raw mode on; that is documented with `reset` as the fix.

### API additions (additive, `/v0`, "since 0.13.0")

- **A0.** `GET /v0/version` gains `features[]`, so `top` can grey out what an older host lacks. A 0.12 host has no list, so `top` treats every new feature as absent.
- **A1.** `?include=verbs`: available verbs with the host's own refusal reasons, and per-Run `dry_run` for the confirm dialogs. `ps --json` stays byte-identical: new data appears only behind `?include=`.
- **A2.** `?include=rate`: a burn rate computed host-side. Until it exists, the sparkline builds client-side from `usage_update` events, starts empty and is labelled "since you opened top".
- **A8.** Engine `BudgetView::limit_uses()` and `tightest()` for the meters.
- **Breach timestamps.** `latched[]` has no time, so "breach since 13:58" needs a new field or the events pull. Until then the time is omitted.
- **Later:**
  - A4: `calls/summary` as an engine aggregate.
  - Run id lookup by unique **suffix**, the random part of the ULID. A prefix is a millisecond timestamp and collides.
  - A3: attach, after AD-20.
  - A6: an event-kind filter.

### Delivery

These are small PRs, each with:
- one ktb intent;
- the four gates (`fmt`, `clippy -D warnings`, `test`, `check_docs.py`);
- a CHANGELOG entry;
- **PR evidence by the Ktesio rule:** real before/after captures committed to the evidence folder with commit-pinned URLs, at 80 and 120 columns, in **light and dark** terminal profiles, for every state the PR touches, with paths cropped.

CI gains a `--no-default-features` build, clippy and test, so the non-`top` path doesn't rot.

| Phase | PRs | Size | Release |
|---|---|---|---|
| **0 Records** | Goal intent, plus the decision records D1 to D14 (ruled 2026-12-12), including the NFR-8 sign-off. The `insta` dev-dependency sign-off happens here, before PR 2.1 needs it. | S | now |
| **1 Colour only, no text change** | 1.1 `status_label` fix (`running`/`active` green; `paused`/`held`/`silent`/`stale`/`best-effort` amber; `failed` red; `registered`/`stopped`/`ended` dim). 1.2 `--color auto\|always\|never`, decided per stream, with argv pre-scanned so clap's own errors obey it, and `TERM=dumb`. 1.3 Palette roles: 16-colour by default, `HEKMA_THEME=brand` for the site shades. | S+S+S | 0.13.0 |
| **2 Text shape** | 2.1 Split `ui` into modules (no behaviour change, adds `insta`). 2.2 State marks with ASCII twins (unset locale means Unicode; ASCII only for `TERM=dumb`, `HEKMA_ASCII=1` or an explicit non-UTF-8 locale; ambiguous-width glyphs tested in a CJK locale). 2.3a Engine `limit_uses`/`tightest`. 2.3b Meters. 2.4a Fleet table and 2.4b `ps` table (priority drop, `--wide`, count titles; piped output stays 80; the `ps` footer stays on stderr). 2.5a/b Cards for every `show`. 2.6 Note diet. | M–L | 0.13.0 |
| **3 Read commands** | 3.1 `status` (an update row from the cache only; honours `HEKMA_NO_UPDATE_CHECK` and `CI`; never blocks). 3.2 `events`: frozen NDJSON `{schema_version, seq, event}`; 409 cursor errors and "no host" mapped to the existing exit codes; `lagged` and `filter-error` as NDJSON records; exit 0 when the host shuts down. 3.3 `why`: the engine `explain()` maps breach to config key, so the CLI only narrates. | M | 0.13.0 |
| **4 `top` read-only** | 4.1a **Dependency spike:** ratatui behind the feature, one frame rendered, proof in the PR body of MSRV 1.96.1, `cargo audit` (and the unsound/unmaintained warnings), musl build, Windows, stripped size delta and coverage. 4.1b Board with `StateSource`, empty/too-small/narrow states. 4.2 `HostSource` with SSE, every banner and host-appear/disappear. 4.3 Fleet, Policies, Calls and Host tabs. 4.4 Run detail with the local log pane. | L | 0.13.0 if 4.1a clears early, else 0.14.0 |
| **5 `top` actions** | 5.1 Host `include=verbs` and per-Run `dry_run`. 5.2 Resume, release and labels with an undo line. 5.3a Split fan-out planning out of `cli/fanout.rs`; 5.3b confirm dialogs for pause, hold, drain, stop, reject and close, with blast radius and marked/Selector fan-out. 5.4 Budget editor: input parsed by an engine helper (or integer tokens and micro-dollars only), with the breach-at-once wording from `breach_confirm.rs`. 5.5 Reroute. | L | 0.14.0 |
| **6 Polish** | 6.1 Structured errors and dropping miette `fancy`. 6.2 Grouped help, plus the `agent send --help` fix that keeps `agent send a --foo` and `-- -x` working, with a test that every subcommand appears in the template. 6.3 `agent logs` columns, `--tail`, `--stream`, and `start --follow`. 6.4 Verb feedback with transitions; the new `--json` on `agent start/register/remove/send` ships **one release before** the bare state word is removed. 6.5 `doctor` (host-only checks marked as such; permission checks through hekma-host's helper or "not checked here"). | M each | 0.14.0 |
| **7 Later** | `calls summary`, `agent usage --since`, Run id suffixes, `top --host https://…` remote (trust model ruled, D13), attach (after AD-20), the event-kind filter. | M–L | 0.15.0+ |

**First PR (1.1):**
1. A worktree from `origin/main`.
2. ktb intent.
3. Replace `status_label` so it matches on the first word.
4. Role tests that pass a forced style instead of the global flag.
5. Before/after PTY captures of `agent list`, `agent show` and `ps --all`, with running, paused and registered agents.
6. CHANGELOG under Fixed.
7. Ship it as a reviewed PR with the gates run as CI runs them.

### Tests that guard all of it

- **Invariance, for every `--json` command:**
  - stdout is byte-identical and the exit code is unchanged across `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `HEKMA_THEME` and `COLUMNS=40/80/132`;
  - the only stderr change is the removed usage note. The update notice and dry-run notes stay where they are.
- **Widths:** 40, 80, 100, 120 and 132. Ids, headers and numbers are never clipped above the card floor, and `est. $` is never lost.
- **TUI:** `TestBackend` snapshots of every state at 120×32, 80×24, 60×20 and 40×12, plus model tests replaying recorded event sequences.
- **Integration:**
  - against a real `hekma serve`, a paused agent shows `‖ paused` within 2 s;
  - a 0.12 host without `features`;
  - a Run compacted (410) while its detail is open;
  - an expired set token;
  - more than 1000 Selector matches;
  - quitting during a long stop.
- **Perf:** a `top-attached` scenario in `perf-budgets` with 25 instances and 1,000 Runs. Its CPU and RSS targets are proposals to be fixed in the baseline JSON, on ubuntu only.

### Rulings

Islam ruled all of them on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations". Each is recorded as a decision, linked to the goal intent `int-enj9yb`.

| # | Ruling | Record |
|---|---|---|
| D1 | The terminal's 16 ANSI colours by default; brand shades with `HEKMA_THEME=brand` (truecolour when `COLORTERM` says so, else 256 colours) | `dec-fvdj5v` |
| D2 | `top` is a module `crates/hekma/src/top/` behind the default-on feature `top`; no new crate | `dec-cbbw07` |
| D3 | Tables drop whole low-priority columns, uppercase dim headers, `--wide`, cards below the floor; supersedes the "ratified 80-column design"; piped output stays 80 | `dec-wgwqm6` |
| D4 | In `top`, anything that ends, parks or breaches a Run asks first with its blast radius; FR-57 recorded as "at least as strict as the CLI verb" | `dec-mwhx8k` |
| D5 | NFR-8: `insta` (dev) approved; `ratatui` (runtime) approved conditional on the PR 4.1a proof | `dec-37q9rg` |
| D6 | `top` is exempt from `dec-pjkccw`'s `--json --dry-run --yes` set | `dec-dzwd00` |
| D7 | `--json` on `agent start/register/remove/send` first; the bare state word goes one release later (it stays in 0.13.0) | `dec-qs5whs` |
| D8 | An open SSE stream keeps an auto-started host alive, capped at 8 h, with the time left on `top`'s Host tab | `dec-vspvyc` |
| D9 | Human output may change in a minor release with a release-note line; `--json` and exit codes stay frozen | `dec-kznagh` |
| D10 | miette diagnostic codes are a stable public surface, listed in `docs/output.md` | `dec-t8ecc9` |
| D11 | The `ps` footer stays on stderr; the title line carries the counts too | `dec-k0ryaq` |
| D12 | Each new JSON schema is approved as designed, versioned `schema_version: 1` and documented: `status`, `why`, `events`, `doctor` and the four verbs' `--json` | `dec-6cawk4` |
| D13 | Remote `top --host https://…` trusts webpki roots plus an optional `--ca-cert <file>`; no platform verifier | `dec-nf3wjs` |
| D14 | Attach (A3) waits until Islam decides AD-20; recorded as deferred, not built | `dec-sft3qv` |

**Open questions to check in code before the PRs that need them:**
- Do the per-Run verbs accept `dry_run`?
- Does the usage ledger keep per-update timestamps?
- Do log records carry a structured kind?
- Does clap 4.6 group subcommands under headings?
- Does an engine helper parse "150M" and dollar input?

**Sites:** nothing changes on hekma.ktesio.dev or ktesio.dev until `top` ships.
- Until then, any TUI image there is a captioned "design sketch".
- After the tag, a real `hekma top` capture made with labelled stand-in agents can replace the illustrated fleet board.
- Before that capture, add `● ‖ ■ █ ░ │ ▴` to the Ktesio Mono subset and re-run `contrast.py`.
