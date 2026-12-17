---
title: Output and colour
description: Where hekma writes what, when it colours its output (--color, NO_COLOR, CLICOLOR_FORCE, TERM=dumb), what each colour means and which shades draw it (HEKMA_THEME), the state marks and their ASCII twins (HEKMA_ASCII), the budget meter, how tables and cards fit the width (--wide), the error block and its stable codes, what a lifecycle verb and agent logs print, and what stays the same for scripts.
---

# Output and colour

`hekma` writes for two readers: a person at a terminal and a script reading a pipe. This page says what each one gets.

## Streams

- **stdout** carries a command's result: a table, a card, a `✓` line, or a `--json` document.
- **stderr** carries everything else: [errors](#errors) (`✗`), warnings (`!`), notes (`• note:`), the update notice, the footers of paged listings (the `hekma ps` count line among them) and the line naming the [columns a table hid](#tables).
- **After `--json`, stderr carries only what a script may need:** the update notice, a dry run's notes, and a command's own warnings. The usage note `hekma agent list` used to print every time is gone; one conditional line (`dollars are off: no Rate configured …`) shows in the human view only, when no Rate is set.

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
| quiet | structure, or at rest | column headers and card labels, the `─` rule of the older tables, the `▸` and `•` markers, a title's counts, `• note:`, the `—` of an empty cell, the secondary cells of `agent config get` (Agent Home, source); `registered`, `stopped`, `ended`, `unsupported` | dim | dim |
| text | a value | everything else, `starting` and `stopping` included | the terminal's own | the terminal's own |

- **The default is the terminal's own 16 colours.** `hekma` names the colour (green, yellow, red, cyan) and your terminal's theme picks the shade, so a light profile, such as macOS Terminal's default, stays readable.
- **`HEKMA_THEME=brand`** opts into the shades of the Hekma site. They are drawn for dark terminals, as the site is. When `COLORTERM` is `truecolor` or `24bit`, `hekma` writes the exact shades as truecolour; otherwise it writes the nearest of the 256 xterm colours, shown in brackets above.
- **`HEKMA_THEME=ansi`**, or an empty value, is the default. Any other value prints one `• note:` line on stderr naming it, and the default palette is used.
- **The theme only picks shades.** Whether a stream is coloured at all is still the [colour rules](#colour) above, so `HEKMA_THEME=brand` in a pipe prints no colour, and `--json` is byte-for-byte the same under every theme.
- **Bold** marks the one subject of a line: the `✓`, `!` or `✗` of a message line, a table's or card's title, and the names and keys you can type in a table. Headers are dim, not bold.
- **A state's mark takes its word's colour.** `● running` is green from the mark to the end of the word, `✗ failed` red. The [budget meter](#budget-meter) is the terminal's own text colour below 80%, warn from 80% and bad from 100%.

```bash
# The site's shades, as truecolour on a terminal that advertises it
HEKMA_THEME=brand COLORTERM=truecolor hekma agent list
```

## Marks

A state word carries a mark in front of it, so a state reads at a glance and without colour. Each mark has an ASCII twin:

| Mark | ASCII | States |
|------|-------|--------|
| `●` | `*` | `running`, `active` |
| `~` | `~` | `starting`, `stopping` |
| `‖` | `=` | `paused`, `held` |
| `?` | `?` | `silent`, `stale` |
| `✗` | `x` | `failed` |
| `■` | `#` | `stopped`, `ended` |
| `○` | `o` | `registered` |
| `▴` | `!` | an Anomaly (the ANOMALIES cell of `hekma ps` and `hekma run show`) |

The other glyphs have twins too: `✓` → `ok`, `▸` → `>`, `•` → `-`, `—` → `-`, `·` → `-`, `…` → `...`, and the meter's `█`, `░` and `│` → `#`, `.` and `|`. Each twin takes one column, as its mark does, except `ok` and `...`, so a table keeps its shape.

`hekma` picks the set once, when the command starts. The first rule that applies wins:

| # | Rule | Set |
|---|------|-----|
| 1 | `HEKMA_ASCII=0` | Unicode |
| 1 | `HEKMA_ASCII` set to anything else but empty | ASCII |
| 2 | `TERM=dumb` | ASCII |
| 3 | the locale (the first set of `LC_ALL`, `LC_CTYPE`, `LANG`) names a codeset other than UTF-8, or is `C` or `POSIX` | ASCII |
| 3 | the locale is Chinese, Japanese or Korean (`zh`, `ja`, `ko`) | ASCII |
| 4 | none of the above, an unset locale included | Unicode |

- **Why CJK locales get ASCII.** Terminals set up for those languages draw East-Asian "ambiguous width" characters, `●`, `○`, `■` and `▸` among them, two columns wide, which would break every column after them. `HEKMA_ASCII=0` turns the Unicode marks back on for a terminal that draws them one column wide.
- **The marks never reach a script.** `--json` carries the state words alone, the same in either set.

```bash
# Plain ASCII, for a log file or an old terminal
HEKMA_ASCII=1 hekma agent list
```

## Budget meter

`hekma agent list`, `hekma ps`, `hekma agent show` and `hekma budget show` draw each budget as one 17-column meter: ten cells, a tick at the limit, one overflow cell and the percentage.

```text
████████░░│   85%      85% of the limit used
██████████│█ 104%      past the limit: the overflow cell fills
░░░░░░░░░░│   <1%      a little used
```

- **Honest rounding.** Cells round down, so a full bar always means the limit is reached; any use shows at least one cell, and use short of the limit never shows all ten. The percentage rounds down below the limit (99.6% is `99%`), reads `100%` at it and rounds up past it, so `over` never reads `100%`. Past 999% it reads `999+`.
- **Colour.** The terminal's own colour below 80%, warn (yellow) from 80%, bad (red) from 100%. The words beside the meter say the same: `2900 left`, or `over 400` once the limit is passed.
- **Which limit.** A table row draws the tightest of the limits set (the one with the least left, as a share), then `+N` for the other limits. A card draws one meter per limit.
- **Dollars are estimates.** A dollar limit's figures come from the configured Rate; the column or block header says `est. $`.

## Tables

`hekma agent list` and `hekma ps` lay their table out to the width:

```text
▸ Fleet  5 agents · 1 failed · 3 running · 1 registered

NAME      STATE         BUDGET (tok, est. $)
nightly   ✗ failed      —
coder     ● running     ████████░░│   85%  2900 left
• note: hidden at this width: kind, supervision, restarts, usage · --wide shows all
```

- **The title counts.** `▸ Fleet` counts the agents by state; `▸ Runs` counts the Runs listed and the healthy open ones. `hekma ps` still writes its count line to stderr too.
- **Attention first.** `hekma agent list` lists failed agents first, then paused, running, starting or stopping, stopped and registered; by name within each.
- **Whole columns drop, nothing is cut.** When the columns do not fit, the least important column goes first, then the next. Ids, names, states, numbers and meters are never cut. A note on stderr names the columns that went; `--wide` shows every column, at full width, whatever the terminal (`hekma agent list --wide` adds AGENT HOME).
- **Headers are upper case and dim; numbers are right-aligned.** There is no rule line under the header.
- **Below 60 columns, each row becomes a card**: its first cell as a heading, then one `LABEL  value` line per column that has a value. A long value wraps at its spaces, the same as in a [card](#cards).
- **Piped output keeps 80 columns.** Without `COLUMNS`, a table in a pipe lays out to 80, so a script that greps the human view sees the same columns as before.

The other tables (`hekma agent usage`, `hekma agent config get`, `hekma calls` and the like) keep their earlier layout: a title, a header and a rule, cells shortened with `…` when the width is short.

## Cards

The `show` views print one card each: `hekma agent show`, `hekma run show`, `hekma budget show`, `hekma policy show`, `hekma binding show`, `hekma proxy show`, `hekma run keys`, `hekma run retention` and `hekma run sweep`.

```text
▸ planner  ● running

KIND         hermes
RESTARTS     0 · restart policy on-failure

BUDGET (est. $)     USED / LIMIT                         LEFT
tokens cumulative   342000 / 400000  ████████░░│   85%  58000
dollars cumulative  $1.52 / $5.00    ███░░░░░░░│   30%  $3.48

ON BREACH    pause
```

- **Labels are upper case and dim, values line up.** A value too long for the width wraps at its spaces onto lines indented to the value column; it is never cut.
- **A limits grid that does not fit** prints each limit as its own small card under its `BUDGET (est. $)` header.
- **A write that happened leads with `✓`.** `hekma policy create` (and `change`, `delete`) and `hekma binding create` print a `✓` line; a dry run does not.

## Errors

A failure prints one block on stderr:

```text
✗ error: No Agent Instance named 'ech01' is registered
  did you mean: echo1
  fix:  List the Fleet with: hekma agent list
  code: hekma::agent::not_found · exit 3
```

- **`✗ error:`** carries what went wrong, in the bad colour (red). `--json` changes nothing here: the block is the same, and stdout stays empty or holds the command's own JSON.
- **`why:`** says what made it wrong, when the error knows: `why:  name must start with a lowercase letter or digit ([a-z0-9])`.
- **`did you mean:`** names a registered agent one or two letters away from a name that was not found.
- **`fix:`** says what to do next, often a command to run.
- **`code:`** is the error's stable code, then the [exit code](commands.md#exit-codes). An error without a code of its own (a usage error clap reports, for example) shows only `code: exit N`.
- **On a terminal the lines wrap** at the width, under their label. In a pipe each part is one line.
- **A refusal is said once.** A `--dry-run` on one Run that would be refused prints its `would refuse` line on stdout and exits with the refusal's code, with no block on stderr.

The words of `why:` and `fix:` may change in a minor version, as all human text may. The codes do not: they are a stable surface, like the exit codes and the `--json` schemas, and a code is only ever added, or removed at a major version.

| Code | Exit | Meaning |
|------|------|---------|
| `hekma::agent::invalid_name` | `2` | The name does not match `^[a-z0-9][a-z0-9_-]*$` |
| `hekma::agent::register_invalid` | `2` | `agent register` flags that contradict each other |
| `hekma::agent::unknown_kind` | `2` | No native adapter has that kind |
| `hekma::agent::unknown_config_key` | `2` | The config key is not a known key |
| `hekma::agent::duplicate_name` | `2` | An Agent Instance already has that name |
| `hekma::agent::drain_bound_invalid` | `2` | A drain bound outside 1..=600000 ms |
| `hekma::agent::open_needs_terminal` | `2` | `hekma agent start --open` needs a terminal on stdin and stdout, and refuses under `CI` |
| `hekma::run::invalid` | `2` | A Run request that cannot be honoured as given |
| `hekma::top::not_a_terminal` | `2` | `hekma top` needs a terminal on stdin and stdout, and refuses under `CI` |
| `hekma::serve::state_dir_busy` | `2` | Another host already serves the state directory |
| `hekma::serve::options_invalid` | `2` | A `hekma serve` option value is out of range |
| `hekma::agent::not_found` | `3` | No Agent Instance has that name |
| `hekma::agent::manifest_not_found` | `3` | No `adapter.toml` at the `--manifest` path |
| `hekma::run::not_found` | `3` | No Run has that id |
| `hekma::agent::not_running` | `4` | The agent is not running |
| `hekma::agent::running_requires_force` | `4` | Removing a running agent needs `--force` |
| `hekma::agent::invalid_transition` | `4` | The agent's state does not allow the verb |
| `hekma::agent::stop_unconfirmed` | `4` | The stop could not be confirmed |
| `hekma::agent::acp_turn_in_flight` | `4` | An ACP turn is still in flight |
| `hekma::agent::memory_hot_swap` | `4` | Memory Backing changes need a stopped agent |
| `hekma::agent::memory_kind_conflict` | `4` | A different Memory Backing kind is attached |
| `hekma::run::invalid_state` | `4` | The Run's state, or its parent's, forbids the request |
| `hekma::agent::capability_unsupported` | `5` | The Capability Declaration forbids it on this OS |
| `hekma::agent::resume_unsupported` | `5` | Resume of an agent whose pause is unsupported here |
| `hekma::agent::interaction_unavailable` | `5` | No input channel this session can reach |
| `hekma::agent::detach_refused` | `5` | A detached start of an `engine-observed` agent |
| `hekma::agent::open_unsupported` | `5` | `hekma agent start --open` on an agent whose app is not supported |
| `hekma::agent::interaction_timed_out` | `6` | The agent did not take its input in time |
| `hekma::agent::io` | `1` | A file or I/O failure |
| `hekma::agent::store` | `1` | The state store failed or is busy |
| `hekma::agent::config` | `1` | The config could not be loaded or applied |
| `hekma::agent::launch_failed` | `1` | The agent's process did not start |
| `hekma::agent::manifest_invalid` | `1` | The manifest is not valid |
| `hekma::agent::manifest_unreadable` | `1` | The manifest could not be read |
| `hekma::agent::contract_incompatible` | `1` | The manifest's contract major is not this engine's |
| `hekma::agent::no_metering_source` | `1` | The adapter declares no usable Metering Source |
| `hekma::agent::no_capabilities` | `1` | The adapter declares no capabilities |
| `hekma::agent::pause_command_failed` | `1` | The adapter's declared pause command failed |
| `hekma::agent::open_failed` | `1` | `hekma agent start --open` could not launch or run the agent's app |
| `hekma::host::unavailable` | `1` | The local Service Host could not be reached or started |
| `hekma::host::refused` | `1` | The Service Host refused the request |
| `hekma::serve::startup_failed` | `1` | `hekma serve` could not start |
| `hekma::self_update::failed` | `1` | `hekma self-update` failed |

A message the engine or the Service Host writes whole (a Run's refusal, for example) is shown on the `error:` line as it is, without `why:` or `fix:`.

## Verb lines

A lifecycle verb on an agent says what changed, on stdout:

```text
✓ echo1 started   ○ registered → ● running   session · host pid 4812
running
✓ echo1 paused   ● running → ‖ paused
paused
✓ echo1 stopped   ● running → ■ stopped   after 12 s
stopped
```

- **The state it left, then the state it is in now**, each with its [mark](#marks). A state that could not be read before the verb is left out rather than guessed.
- **Facts follow, dim:** how a started agent is supervised and the host's pid; how long a stop or a drain waited.
- **The bare state word** (`running`, `paused`, `stopped`) still follows on its own line. It goes in the next minor version; a script should read `--json` (`agent start`, `register`, `remove` and `send` print one versioned document) or the exit code.
- **A waiting line.** When stderr is a terminal and `start`, `stop` or `drain` has waited a second, a dim line counts the seconds, `… stopping echo1 · 12 s`, against the window when `stop --timeout` sets one (`… stopping echo1 · 12 s of 30 s`), and is cleared when the verb returns. In a pipe, or under `--json`, there is none.
- **A next step.** When stderr is a terminal, `start` adds `next: hekma agent logs <name> --follow` and `pause` adds `next: hekma agent resume <name>`, dim, on stderr.
- **A set says it once.** A verb on a Selector prints one summary, `✓ Stopped 2 Runs matching team=core`, then one row per Run with its columns aligned (see [Selectors on the lifecycle verbs](commands.md#selectors-on-the-lifecycle-verbs)). A note every row would carry, such as `budget set`'s Run-scoped note, is printed once after the rows.

## Agent logs

`hekma agent logs` prints three columns: the timestamp (dim), the stream (`out`, `err` in the warn colour, `engine` in the handle colour, padded to six) and the line as captured:

```text
2026-12-13T03:12:43Z  err     cache miss on returns.csv, fetching again
2026-12-13T03:12:47Z  engine  ▴ engine: running -> paused (breach: cumulative tokens)
! nightly is paused: breach of cumulative tokens. No further output until it is resumed.
  resume  hekma agent resume nightly
```

The engine line a budget breach wrote is marked `▴` (`!` in ASCII) in bold red. The mark comes from the agent's recorded transitions, never from the words, so output that says the same thing is not marked. When `--follow` ends because a breach paused or stopped the agent, the last lines (stderr) name the breach and the command that undoes it. `--json` stays one NDJSON record per line, unchanged; `--tail N` and `--stream` cut both forms the same way.

## Environment variables

These variables change how `hekma` writes its output. None of them is ever passed on to an agent.

| Variable | Effect |
|----------|--------|
| `NO_COLOR` | Set to any value: no colour on either stream. `--color always` still wins. |
| `CLICOLOR_FORCE` | Set to anything but empty or `0`: colour on both streams, piped or not. `NO_COLOR` and `--color never` still win. |
| `CLICOLOR` | `0`: no colour, unless `CLICOLOR_FORCE` or `--color always` says otherwise. |
| `TERM` | `dumb`: no colour, unless `CLICOLOR_FORCE` or `--color always` says otherwise, and the [ASCII twins](#marks) unless `HEKMA_ASCII=0`. |
| `HEKMA_THEME` | `brand`: draw the [palette](#palette) in the Hekma site's shades. `ansi` or unset: the terminal's own 16 colours (the default). Any other value is named in a stderr note and the default is used. It never turns colour on or off. |
| `COLORTERM` | `truecolor` or `24bit`: with `HEKMA_THEME=brand`, the shades are written as truecolour; otherwise as the nearest of the 256 xterm colours. Without `HEKMA_THEME=brand` it changes nothing. |
| `HEKMA_ASCII` | `1` (any value but empty or `0`): the [ASCII twins](#marks) of every mark. `0`: the Unicode marks, whatever `TERM` or the locale says. It never changes `--json`. |
| `LC_ALL`, `LC_CTYPE`, `LANG` | The first one set is the locale. A codeset other than UTF-8, `C`, `POSIX` or a Chinese, Japanese or Korean locale picks the [ASCII twins](#marks); `HEKMA_ASCII` overrides it. |
| `COLUMNS` | The width tables and cards lay out to. Without it, the terminal's width (80 columns when stdout is piped on Unix, 79 on Windows), kept between 40 and 132. Below 60, the [tables](#tables) print each row as a card. `--wide` ignores it for the columns a table would drop. |

The variables that change what `hekma` does, such as `HEKMA_STATE_DIR` and `HEKMA_NO_UPDATE_CHECK`, are listed under [Environment variables](commands.md#environment-variables) in the command reference.

## JSON documents

Every `--json` document starts with `schema_version`. The documents below are
at version `1`. A new field may appear in a minor release, so a parser should
ignore fields it does not know; a field is renamed or removed only with a new
`schema_version`, announced in the release notes. Times are RFC 3339 in UTC.
Money is integer micro-dollars (1,000,000 = $1.00) with an `estimate_label`,
never a formatted string.

### `hekma agent kinds --json`

```json
{
  "schema_version": 1,
  "kinds": [
    {"kind": "acp", "summary": "Any Agent Client Protocol agent; name it with --command"}
  ],
  "acp_agents": [
    {"id": "opencode", "name": "opencode", "command": "opencode", "args": "acp",
     "tested": "yes", "third_party_adapter": false, "on_path": true}
  ]
}
```

- `kinds`: every value `--kind` takes. `summary` is for people and may change.
- `acp_agents`: the [Adapter Gallery](adapters.md)'s agents for the `acp` kind; `tested` says how far each was run. `id` is the agent's page there, `command` and `args` are what `--command` and `--args` take (`args` is empty when there are none), and `third_party_adapter` is `true` when the command is an adapter rather than the agent itself.
- `tested`: `yes`, `start-only` or `no`.
- `on_path`: a file of that name is on this command's `PATH`. It is not run.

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
    {"id": "secrets-file", "status": "fail", "detail": "<state>/secrets.toml must be readable only by its owner (mode 0o644 grants group/other access)", "fix": "chmod 600 '<state>/secrets.toml'"},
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
