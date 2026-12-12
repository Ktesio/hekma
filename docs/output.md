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
