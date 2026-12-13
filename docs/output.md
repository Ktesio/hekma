---
title: Output and colour
description: Where hekma writes what, when it colours its output (--color, NO_COLOR, CLICOLOR_FORCE, TERM=dumb), what each colour means and which shades draw it (HEKMA_THEME), the state marks and their ASCII twins (HEKMA_ASCII), the budget meter, how tables and cards fit the width (--wide), and what stays the same for scripts.
---

# Output and colour

`hekma` writes for two readers: a person at a terminal and a script reading a pipe. This page says what each one gets.

## Streams

- **stdout** carries a command's result: a table, a card, a `✓` line, or a `--json` document.
- **stderr** carries everything else: errors (`✗`), warnings (`!`), notes (`• note:`), the update notice, the footers of paged listings (the `hekma ps` count line among them) and the line naming the [columns a table hid](#tables).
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
