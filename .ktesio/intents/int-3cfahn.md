+++
id = "int-3cfahn"
kind = "intent"
title = "CLI polish: structured errors, grouped help, agent logs columns, verb lines, --json on four agent verbs"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-zmhadn"]
paths = ["crates/hekma/src/error.rs", "crates/hekma/src/ui", "crates/hekma/src/cli/agent.rs", "crates/hekma/src/cli/lifecycle.rs", "crates/hekma/src/cli/fanout.rs", "docs/output.md", "docs/commands.md"]
tags = ["cli-visual", "hekma-terminal", "status-done"]
+++

Plan PRs 6.1 to 6.4 of the terminal goal (int-enj9yb, phase 6: polish), built as one combined PR (C4) under rulings D7, D9, D10 and D12 and plan corrections #5, #22 and #23. Before, an error was one red sentence with its remedy run in, `hekma --help` listed 16 commands in one flat block, `hekma agent send --help` was a usage error, `agent logs` printed `<at> [agent-out] <text>` with no way to cut it, a breach line looked like every other engine line, each lifecycle verb printed a sentence and the bare state word, and `agent start`, `register`, `remove` and `send` had no `--json`.

Acceptance checks:
ac1: Given PR 6.1, then every crate diagnostic carries its message split into a head, an optional why and a fix (Display and every `--json` refusal unchanged), stderr shows `✗ error:`, `why:`, `did you mean:` (a registered agent at most two edits away, hand-rolled edit distance), `fix:` and `code: <miette code> · exit N`, a single dry-run refusal prints once (the stdout plan line, the same exit code, no stderr block), miette's `fancy` feature is dropped with a removals-only `cargo tree` diff, and the 38 codes are listed with their exit codes in `docs/output.md`, pinned by a test.
ac2: Given PR 6.2, then `hekma --help` groups the commands (Agents, See what happens, Runs, Steer on the wire, Metering proxy, Host and this binary) with a Start here block, a test fails when a visible command sits in no group or two, `hekma agent send --help` (straight after `send`) prints the help and exits 0 while `agent send a --foo`, `agent send a -- -x` and `agent send a --help` send their text, and the long sentences of `pause`, `drain`, `usage` and `governance-vectors` move into their own help.
ac3: Given PR 6.3, then `agent logs` prints `<at>  <stream>  <text>` with a dim timestamp and a coloured `out`/`err`/`engine` column, `--tail N` and `--stream out|err|engine` cut the dump (and NDJSON) the same way, the breach line is marked from the recorded `BudgetExceeded` transition (`TransitionEvent::engine_line_text` and its timestamp), never from its words, a follow ended by a breach names it and the undo command, `agent start --follow` follows after the start, and the NDJSON shape is unchanged.
ac4: Given PR 6.4, then `agent start`, `stop`, `pause`, `resume` and `drain` print `✓ <name> <verb>   <state before> → <state now>   <facts>`, a once-a-second waiting line runs on terminal stderr only for start, stop and drain (a plain thread), a Selector act prints one summary and aligned per-Run rows with a shared note said once, `agent start`, `register`, `remove` and `send` take `--json` (schema_version 1, documented), send's flags go before the text (documented and tested), and the bare state word stays this release (D7) with the CHANGELOG naming its removal in the next minor.
ac5: Given any change here, then exit codes and every existing `--json` document are unchanged, no async or OS cfg enters `crates/hekma`, and money still goes only through `render_dollars*`.
