---
title: "hekma top"
description: "A live, read-only terminal view of the Fleet: Runs attention first, budget meters, burn rate, events, and a detail view for each Run."
---

# `hekma top`

`hekma top` is a live, full-screen view of the Fleet in the terminal. It
shows every open Run with the ones that need you first, each Run's budget
meter and burn rate, the live events, and tabs for the Fleet, Policies,
calls and the Service Host. `enter` opens one Run: its budget, usage, its
own events and its agent's log.

It only reads. No key in `top` pauses, stops, holds or changes anything, and
it never starts a Service Host. Use `hekma agent`, `hekma hold` and
`hekma budget` to act.

```bash
hekma top
hekma top --selector env=prod
hekma top --read-only --limit 500
```

| Flag | Meaning |
|---|---|
| `--selector key=value[,key=value...]` | Only Runs carrying all these labels, as on `hekma ps`. It is sent to the host (`?selector=` on `/v0/runs` and `/v0/events`); `/` changes it while `top` runs |
| `--limit <n>` | How many healthy Runs to read per page: default 200, at most 1000, `0` means the most. The Runs that need you are always read in full |
| `--read-only` | Hide the agent log pane. Agents print secrets to their logs; use this on a wall screen or in a screen share |
| `--mouse` | Capture the mouse: a click selects, the wheel scrolls, a double-click opens. Off by default, because capturing the mouse stops the terminal's own select and copy of a Run id. `m` turns it on and off |

`top` has no `--json`, `--dry-run` or `--yes`: it is an interactive view with
no document to print and nothing to confirm. For the same data in a script,
use `hekma ps --json` (the Runs) and `hekma events --json` (the live events).

## Where the data comes from

- **No Service Host running.** `top` opens the state directory read-only and
  reads it every 2 seconds. A banner says so: `No Service Host is running.
  This is the state directory as it is on disk.` Live events need a host, so
  the events tail stays empty.
- **A host is running.** `top` finds it through `control.json` (the same way
  `hekma status` does) and reads the Control API: the Runs that need you in
  full (`/v0/runs?view=exceptions`), then the healthy Runs a page at a time as
  you scroll (`view=all`), the Fleet (`/v0/fleet`), and the tab you are on
  (`/v0/policies`, `/v0/calls`, `/v0/host`). One `GET /v0/events` stream
  follows the board's event kinds (`transition`, `budget_breach`,
  `usage_update`, `run`). An event marks the board out of date, and it is read
  again at most four times a second; a full read runs every 2 seconds
  whatever happens.
- **A host starts or stops while `top` runs.** `top` moves to a host when its
  `control.json` appears, and back to the state directory when it goes.

The stream heals itself. When the host says the stream fell behind
(`lagged`), `top` reads everything again and says so once. When the stream
drops, `top` resumes after the last event it saw (`Last-Event-ID`); if the
host no longer holds that event, it reads everything again and follows from
now. A stream that sends nothing for 45 seconds, three of the host's 15-second
keep-alives, is treated as dropped, so a connection that died without closing
does not freeze the screen. A `401` makes `top` read `control.json` again once,
because a restarted host has a new token.

When the host stops answering, the rows stay on screen with an amber banner:
`The Service Host stopped answering at 14:02:07Z. Rows show the last data.`,
the age of the data, and the next attempt. `top` tries again after 1, 2, 4, 8
and then 15 seconds; `ctrl-r` tries now. A host that stays gone for about 30
seconds with its `control.json` left behind (it crashed) is treated as gone,
and `top` reads the state directory again.

An open `top` keeps an auto-started host from idling out, as `hekma events`
does, for at most 8 hours. Only its event stream holds the host: its
2-second reads are marked passive (`X-Hekma-Passive`), so they never count
as activity, and past the cap the host idles out as usual and `top` goes
back to reading the state directory. The Host tab shows how much of that
hold is left. A host older than 0.13 has no cap and counts every read, so it
stays up while `top` is open. A read the host takes more than 10 seconds to
answer counts as the host not answering.

## The board

```text
┌─ hekma top ───────────────────────────────────────────── ● live · 14:02:07Z ─┐
│ [1 RUNS]  2 Fleet   3 Policies   4 Calls   5 Host      5 listed · 3 need you │
├─ YOUR FLEET · all open Runs · attention first ────────────── selector: none ─┤
│   RUN             CONTROL     STATUS    ANOMALIES       BUDGET (tightest)    │
│ ▸ …5YY37YCD       announced   ● active  breach[warn]    ██████████│█ 104%    │
│   docs-writer     supervised  ‖ held    —               ███░░░░░░░│   38%    │
│   …710NP5MW       wire        ? silent  —               — no limit           │
│   pay-triage      supervised  ● active  —               █████░░░░░│   56%    │
│   claims-b        supervised  ■ ended   —               — no limit           │
```

- **Order.** Attention first: a Run with an Anomaly, then `held`, `silent`
  and `stale`, then `active`, with ended Runs last; the fullest budget first
  within each. `s` cycles through fullest budget, fastest burn, newest and
  name.
- **The selection is a Run, not a row.** The board re-sorts as data arrives,
  and the cursor stays on the Run you picked.
- **Names.** A Run that owns an agent's process shows the agent's name; a
  wire Run its identity (`unattributed`, `binding acme`, an external id);
  anything else `…` and the last 8 characters of its id. The full id is in the
  detail.
- **Meters** are the same 17-column meter `hekma ps` draws, for the tightest
  limit. From 110 columns the board adds the agent's kind, the burn rate and
  what is left; from 100x28 it shares the screen with the selected Run and the
  events tail.
- **Burn rate.** The tokens a second over the last 60 seconds, read by the
  engine (`?include=rate` from a host): `≈ 1.2k`, and in the detail
  `≈ 1.2k tok/s, 60 s average` with how long until the tightest token limit
  at that rate. `—` when there are fewer than two usage records in the window,
  and for a held or ended Run. A host older than 0.13 does not report it, and
  `top` says so instead of guessing.
- **Ended Runs** stay, dimmed, until `Z` clears them, so rows never vanish on
  their own.

Sizes: from 80 columns the board is a table; from 60 to 79 each Run is a
two-line card; below 60x12 `top` only says `terminal too small (60×12
needed) · use hekma ps`.

## The Run detail

`enter` opens the selected Run, `esc` goes back. The detail shows the Run's
status, Control Depth and custody, its full id, its Anomalies with when each
breach latched, one meter per configured limit with the breach action and the
Policy it came from, the burn rate, the usage, the Run's own events (and its
agent's transitions, for the Run that owns the process) and the agent's log.

The log pane is titled `LOG · read from this machine's disk`: it is the same
file `hekma agent logs` reads, on this machine, not something the host sends.
`--read-only` hides it.

A Run that ends while open says so. A Run compacted past the retention window
(`410` from the host) shows the summary the host kept. A host older than 0.13
cannot say when a breach latched, and the detail says that instead.

## The tabs

| Tab | Shows |
|---|---|
| `1` Runs | The board |
| `2` Fleet | Every Agent Instance, registered and stopped ones included: kind, lifecycle state (`● running`, `‖ paused`, ...), restarts, its tightest limit |
| `3` Policies | Each Policy: its Selector and its limits |
| `4` Calls | The metering proxy's per-call records, problems first, then the newest |
| `5` Host | The host's pid, build, Handoff Mode and its check, the Shim, recovery at start, the proxy address and identity headers, the open event streams and how long they hold an auto-started host, and the features the host lists |

## Keys

| Key | Does |
|---|---|
| `↑` `↓`, `j` `k` | Move |
| `PgUp` `PgDn`, `g` `G` | Page, first, last |
| `enter` | Open the selected Run |
| `esc` | Back, or cancel what you are typing |
| `1` to `5` | Switch tab |
| `/` | A Selector, in the `--selector` grammar, sent to the host. An empty one clears it |
| `f` | Find by name or id among the loaded rows |
| `s` | Sort: attention, fullest budget, fastest burn, newest, name |
| `x` | Only the Runs that need you, or every open Run |
| `Z` | Clear ended Runs from the board |
| `m` | Mouse on or off |
| `?` | The key help |
| `ctrl-r` | Read and reconnect now |
| `ctrl-l` | Redraw the screen |
| `q`, `ctrl-c` | Quit |

The footer shows only the keys that work where you are.

## Colour, glyphs and the terminal

`top` follows the same colour rules as every other command: `--color`,
`NO_COLOR`, `CLICOLOR_FORCE` and `TERM=dumb`. With colour off the screen is
monochrome, and every state still carries its mark and its word. The ASCII
glyphs (`HEKMA_ASCII=1`, a non-UTF-8 locale) apply too.

`top` needs a terminal on both stdin and stdout, and refuses under `CI` set to
a true value. Either way it exits `2` and names `hekma ps --json` and
`hekma events`.

The terminal is restored when `top` exits, on `q`, `ctrl-c` or a panic. A
`SIGTERM` or `SIGHUP` (a closed SSH session, `kill`) ends the process before
it can restore anything; if the terminal is left raw, type `reset` and press
enter. `ctrl-z` does not suspend `top`: the terminal is in raw mode, so it
reaches `top` as a key, which ignores it.

## Building without it

`top` is behind the `hekma` crate's default-on `top` cargo feature.
`cargo install hekma --no-default-features` builds the CLI without it and
without its terminal dependency, ratatui. Release binaries include it.
