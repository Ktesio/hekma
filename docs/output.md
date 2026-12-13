---
title: Output and colour
description: Where hekma writes what, when it colours its output (--color, NO_COLOR, CLICOLOR_FORCE, TERM=dumb), what each colour means and which shades draw it (HEKMA_THEME), and what stays the same for scripts.
---

# Output and colour

`hekma` writes for two readers: a person at a terminal and a script reading a pipe. This page says what each one gets.

## Streams

- **stdout** carries a command's result: a table, a card, a `✓` line, or a `--json` document.
- **stderr** carries everything else: errors (`✗`), warnings (`!`), notes (`• note:`), the update notice and the footers of paged listings.

So `--json` on stdout is always machine-parseable, whatever else the command says. The [exit codes](commands.md#exit-codes) carry the outcome, so a script never has to parse stderr.

## Colour

Colour is decided once per stream, when the command starts. The first rule that applies wins:

| # | Rule | stdout and stderr |
|---|------|-------------------|
| 1 | `--color always` | coloured, piped or not |
| 1 | `--color never` | never coloured |
| 2 | `NO_COLOR` is set, to any value | not coloured |
| 3 | `CLICOLOR_FORCE` is set to anything but empty or `0` | coloured, piped or not |
| 4 | `TERM=dumb` | not coloured |
| 5 | `CLICOLOR=0` | not coloured |
| 6 | none of the above (`--color auto`, the default) | each stream is coloured when it is a colour terminal |

- **Only rule 6 tells the streams apart.** With stdout piped into a file and stderr on a terminal, an error's `✗` is still red.
- **`--color` is global.** It goes before or after the subcommand: `hekma --color never ps` and `hekma ps --color never` are the same. In `hekma agent send <name> <text>` and `hekma agent config set <name> <key> <value>` too, which otherwise take a text or value that starts with a hyphen as is, `--color` and `--color=<when>` are the flag, never the text or value: to pass either as text, put `--` before it.
- **clap's own output follows the same choice.** That covers a usage error such as `hekma --color never bogus`, and `--help`. In help, the things you can type take the handle colour (cyan), placeholders are dim and the section headings bold. In an error, the `error:` label takes the bad colour (red) and a rejected value the warn colour (yellow). Help follows the [palette](#palette) too.
- **Colour never changes the words.** With colour off, a line holds exactly the characters it holds with colour on, minus the ANSI escape codes.
- **`--json` never carries colour.** Its stdout is byte-for-byte the same under `--color always` and `--color never`, and its exit code is the same.

What each colour means is the [palette](#palette) below; which state word takes which colour is listed under [State colours](commands.md#state-colours).

### Examples

```bash
# Colour in a pager, which reads a pipe
hekma --color always ps | less -R

# No colour at all, even on a terminal
NO_COLOR=1 hekma agent list

# A script reading JSON never sees colour, whatever the terminal says
hekma ps --json --color always > runs.json
```

## Palette

Colour means a state, or something you can type, and nothing else. Every coloured piece of output has one of six roles:

| Role | Means | Where | Default (`ansi`) | `HEKMA_THEME=brand` |
|------|-------|-------|------------------|---------------------|
| ok | working as asked | `running`, `active`, `guaranteed`; the `✓` of a success line | green | `#39ff88` (256-colour: 84) |
| warn | needs a look | `paused`, `held`, `silent`, `stale`, `best-effort`; the `!` of a warning | yellow | `#ffb000` (214) |
| bad | broken | `failed`; the `✗` of an error | red | `#ff4d5e` (203) |
| handle | something you can type | agent names, capability names and config keys in tables; commands and flags in help | cyan | `#3ee6ff` (81) |
| quiet | structure, or at rest | column headers, the `─` rule, the `▸` and `•` markers, row counts, `• note:`, the secondary cells of `agent list` and `agent config get` (budget, usage, Agent Home, source); `registered`, `stopped`, `ended`, `unsupported` | dim | dim |
| text | a value | everything else, `starting` and `stopping` included | the terminal's own | the terminal's own |

- **The default is the terminal's own 16 colours.** `hekma` names the colour (green, yellow, red, cyan) and your terminal's theme picks the shade, so a light profile, such as macOS Terminal's default, stays readable.
- **`HEKMA_THEME=brand`** opts into the shades of the Hekma site. They are drawn for dark terminals, as the site is. When `COLORTERM` is `truecolor` or `24bit`, `hekma` writes the exact shades as truecolour; otherwise it writes the nearest of the 256 xterm colours, shown in brackets above.
- **`HEKMA_THEME=ansi`**, or an empty value, is the default. Any other value prints one `• note:` line on stderr naming it, and the default palette is used.
- **The theme only picks shades.** Whether a stream is coloured at all is still the [colour rules](#colour) above, so `HEKMA_THEME=brand` in a pipe prints no colour, and `--json` is byte-for-byte the same under every theme.
- **Bold** marks the one subject of a line: the `✓`, `!` or `✗` of a message line, a table's title, and the names and keys you can type in a table. Headers are dim, not bold.

```bash
# The site's shades, as truecolour on a terminal that advertises it
HEKMA_THEME=brand COLORTERM=truecolor hekma agent list
```

## Environment variables

These variables change how `hekma` writes its output. None of them is ever passed on to an agent.

| Variable | Effect |
|----------|--------|
| `NO_COLOR` | Set to any value: no colour on either stream. `--color always` still wins. |
| `CLICOLOR_FORCE` | Set to anything but empty or `0`: colour on both streams, piped or not. `NO_COLOR` and `--color never` still win. |
| `CLICOLOR` | `0`: no colour, unless `CLICOLOR_FORCE` or `--color always` says otherwise. |
| `TERM` | `dumb`: no colour, unless `CLICOLOR_FORCE` or `--color always` says otherwise. |
| `HEKMA_THEME` | `brand`: draw the [palette](#palette) in the Hekma site's shades. `ansi` or unset: the terminal's own 16 colours (the default). Any other value is named in a stderr note and the default is used. It never turns colour on or off. |
| `COLORTERM` | `truecolor` or `24bit`: with `HEKMA_THEME=brand`, the shades are written as truecolour; otherwise as the nearest of the 256 xterm colours. Without `HEKMA_THEME=brand` it changes nothing. |
| `COLUMNS` | The width tables lay out to. Without it, a table uses the terminal's width (80 columns when stdout is piped on Unix, 79 on Windows), kept between 40 and 132. |

The variables that change what `hekma` does, such as `HEKMA_STATE_DIR` and `HEKMA_NO_UPDATE_CHECK`, are listed under [Environment variables](commands.md#environment-variables) in the command reference.

## JSON documents

Every `--json` document starts with `schema_version`. The documents below are
at version `1`. A new field may appear in a minor release, so a parser should
ignore fields it does not know; a field is renamed or removed only with a new
`schema_version`, announced in the release notes. Times are RFC 3339 in UTC.
Money is integer micro-dollars (1,000,000 = $1.00) with an `estimate_label`,
never a formatted string.

### `hekma status --json`

```json
{
  "schema_version": 1,
  "host": {
    "running": true,
    "pid": 4812,
    "hekma_version": "0.13.0",
    "control": "127.0.0.1:59607",
    "autostarted": true,
    "version_skew": false,
    "stale_control_file": false,
    "event_streams": {"open": 1, "hold_cap_secs": 28800, "hold_remaining_secs": 28630}
  },
  "proxy": {"url": "http://127.0.0.1:63330", "identity_headers": true},
  "state": {"schema": "current"},
  "fleet": {"agents": 3, "states": {"registered": 2, "running": 1}},
  "runs": {"need_you": 1, "healthy_open": 4},
  "update": {
    "state": "up-to-date",
    "current": "0.13.0",
    "latest": "0.13.0",
    "checked_at": "2026-12-12T08:00:00Z",
    "disabled_by": null
  }
}
```

- `host`: with no host running, `running` is `false` and the other fields are
  `null` or `false`. `stale_control_file` is `true` when `control.json` names
  a process that does not answer; `pid` is then the one it names.
  `version_skew` is `true` when the host is from another build than this
  command. `event_streams` is the host's own `event_streams` object, `null`
  from an older host or with none running.
- `proxy`: `url` is `null` until a host has recorded one; `identity_headers`
  is `null` when it could not be read.
- `state.schema`: `current`, `migration-pending` (with `found` and `current`,
  the two schema versions) or `unreadable` (with `detail`). `fleet` and `runs`
  are `null` unless the schema is `current`.
- `runs`: `need_you` counts the Runs `hekma ps` lists, `healthy_open` the open
  Runs it leaves out.
- `update.state`: `up-to-date`, `available`, `unknown` (no check cached yet)
  or `disabled`, when `disabled_by` names the variable that turned checks off
  (`HEKMA_NO_UPDATE_CHECK`, `KTESIO_NO_UPDATE_CHECK` or `CI`).

### `hekma events --json`

One record per line (NDJSON), each a complete JSON document:

```text
{"schema_version": 1, "seq": 1042, "event": {"kind": "proxy_setting", "schema_version": 1, "setting": "identity-headers", "value": "on", "at": "2026-12-12T09:14:03Z"}}
{"schema_version": 1, "seq": null, "event": {"kind": "lagged", "skipped": 12}}
```

- `seq` is the event's position in the host's outbox, the value `--since`
  takes to resume after it.
- `event` is the host's frame as it sent it, the same object
  `GET /v0/events` carries; its `kind` is one of the kinds `--kinds` takes.
- The host's own markers are records with `"seq": null`:
  `{"kind": "lagged", "skipped": N}` (this stream fell behind and the host
  skipped N events), `{"kind": "filter-error", ...}` (an event was dropped
  because its labels could not be read for the Selector) and
  `{"kind": "replay-error", ...}` (the replay after `--since` failed; the
  stream ends, and the command exits `2`).

### `hekma why <agent|run> --json`

```json
{
  "schema_version": 1,
  "target": "my-agent",
  "subject": "agent",
  "run_id": "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
  "state": "paused",
  "since": "2026-12-12T09:20:41Z",
  "causes": [
    {
      "kind": "breach",
      "detail": "the per-run tokens limit was crossed; its breach action is pause",
      "config_key": "budget.tokens.per_run",
      "source": "policy:team-core",
      "since": "2026-12-12T09:20:41Z"
    }
  ],
  "remedies": [
    {"action": "raise", "command": "hekma policy change team-core --tokens-per-run <amount>", "available": true}
  ]
}
```

The document is the engine's `Explanation`, as `Engine::explain` returns it.
`subject` is `agent` or `run`; `target` is the agent's name, or the whole Run
id when you gave a suffix. `run_id` is the open Run of an agent (absent when
it has none). `since`, and a cause's `config_key`, `source` and `since`, are
absent when they do not apply; a remedy's `reason` is there only when
`available` is `false`. An empty `causes` means nothing holds the target.

### `hekma doctor --json`

```json
{
  "schema_version": 1,
  "ok": false,
  "checks": [
    {"id": "secrets-file", "status": "fail", "detail": "<state>/secrets.toml must be readable only by its owner (mode 0o644 grants group/other access); fix it with: chmod 600 '<state>/secrets.toml'", "fix": "chmod 600 '<state>/secrets.toml'"},
    {"id": "handoff", "status": "skip", "detail": "host-only: no host is running, and doctor never starts one"}
  ]
}
```

`ok` is `false` when any check's `status` is `fail`, and the command then
exits `1`. `status` is `ok`, `warn`, `fail` or `skip` (not checked here).
`fix` is there only when there is something to do. The ids are listed under
[`hekma doctor`](commands.md#hekma-doctor---json); a new check may be added
in a minor release.

### `hekma calls summary --json`

```json
{
  "schema_version": 1,
  "by": "model",
  "from": "2026-12-01T00:00:00Z",
  "to": null,
  "groups": [
    {
      "key": "claude-sonnet-4-5",
      "calls": 42,
      "problems": 1,
      "tokens": {"input": 120400, "output": 30210, "cached": 88000},
      "unknown_token_calls": 0,
      "cost": {"micros": 812345, "estimate_label": "estimated"},
      "unpriced_calls": 0
    }
  ],
  "totals": {
    "calls": 42,
    "problems": 1,
    "tokens": {"input": 120400, "output": 30210, "cached": 88000},
    "unknown_token_calls": 0,
    "cost": {"micros": 812345, "estimate_label": "estimated"},
    "unpriced_calls": 0
  },
  "scan_limited": false
}
```

The same document as `GET /v0/calls/summary`. A group's `key` is the model,
run id, binding or UTC day, and is absent for calls that carry none (no model,
no binding). `cost` is `null` when no Rate priced any of the group's calls;
`unpriced_calls` counts the ones left out of it. `scan_limited` is `true` when
the scan budget stopped before the window's start, and `skipped_files` lists
any calls file that could not be read.

### `hekma agent usage <name> --since <period> --json`

```json
{
  "schema_version": 1,
  "instance": "my-agent",
  "from": "2026-12-11T09:00:00Z",
  "events": 18,
  "input_tokens": 52000,
  "output_tokens": 9100,
  "cached_tokens": 30000,
  "cost_micros": 233100,
  "estimate_label": "estimated",
  "unpriced_events": 0
}
```

The engine's `UsagePeriod`: the ledger rows recorded at or after `from`.
`cached_tokens` is `null` when a row did not report its cached count;
`cost_micros` is `null` and `estimate_label` absent when no Rate priced any
row, and `unpriced_events` counts the rows no Rate priced.
