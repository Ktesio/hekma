+++
id = "int-k02m2p"
kind = "intent"
title = "Decide colour per stream once at startup, with a global --color flag"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-69r12w"]
paths = ["crates/hekma/src/ui/color.rs", "crates/hekma/src/lib.rs", "docs/output.md"]
tags = ["cli-visual", "hekma-terminal", "status-done"]
+++

Plan PR 1.2 of the terminal goal (int-enj9yb, phase 1: colour only, no text change). `hekma` had no `--color` flag, styled its stderr lines (`✗`, `!`, `• note:`) by stdout's colour decision, let `CLICOLOR_FORCE` beat `NO_COLOR`, and left clap's usage errors and help to clap's own detection. Colour is now decided once per stream at startup and applied before any output; clap's output follows the same decision and is styled in the CLI's 16-colour roles.

Acceptance checks:
ac1: Given the global `--color auto|always|never`, then it is accepted before or after any subcommand, `always` colours both streams even when piped, `never` colours neither, and both beat every environment variable.
ac2: Given `--color auto` (the default), then the first rule that speaks decides: `NO_COLOR` set (any value) means no colour, then `CLICOLOR_FORCE` set to anything but empty or `0` means colour, then `TERM=dumb` or `CLICOLOR=0` mean no colour, and otherwise each stream is coloured when it is a colour terminal.
ac3: Given stdout piped and stderr a terminal (or `--color always` with both piped), then an error's `✗`, a warning's `!` and a `• note:` on stderr are styled by stderr's decision, not stdout's.
ac4: Given a clap usage error or `--help`, then it obeys a `--color` found by pre-scanning argv before clap parses (`hekma --color never bogus` under `CLICOLOR_FORCE=1` prints no ANSI and exits 2), and its styles use the CLI's roles: literals cyan, placeholders dim, `error:` red and bold, a rejected value yellow, headings bold.
ac5: Given any `--json` command, then its stdout is byte-identical and its exit code unchanged under `--color always`, `--color never`, `CLICOLOR_FORCE=1` and `NO_COLOR=1`, and it carries no ANSI.
ac6: Given the docs, then `docs/output.md` states the colour rules and the variables, `docs/commands.md` lists `HEKMA_STATE_DIR` and `HEKMA_NO_UPDATE_CHECK` with the `KTESIO_*` names as legacy, and the stale "no axum" comment in `crates/hekma/Cargo.toml` is corrected.
