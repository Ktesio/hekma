+++
id = "int-hq4t2a"
kind = "intent"
title = "Line-mode look: ui modules, state marks, budget meters, priority-drop tables, cards, one usage note"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-115qb4"]
paths = ["crates/hekma/src/ui", "crates/hekma/src/cli/limits.rs", "crates/hekma-engine/src/domain/limit_use.rs", "docs/output.md"]
tags = ["cli-visual", "hekma-terminal", "status-done"]
+++

Plan PRs 2.1 to 2.6 of the terminal goal (int-enj9yb, phase 2: text shape), built as one combined PR under rulings D3, D5, D9 and D11 and plan corrections #6, #7, #8, #9, #10, #12, #15 and #32. Before, `crates/hekma/src/ui.rs` held every rendering helper in one file, state words had no mark, every budget was a different text cell per surface, tables cut cells to fit 80 columns, each `show` had its own layout, and `agent list` printed a 280-character Usage Ledger note on every call, after `--json` too.

Acceptance checks:
ac1: Given PR 2.1, then `ui.rs` is split into `ui/` modules (look, marks, status, meter, table, card, palette, color) re-exporting the earlier API, insta (with `filters`) is a dev-dependency only, `ui::testing` renders a table or card in a forced look, and `cargo +1.96.1 check` passes.
ac2: Given PR 2.2, then every state word carries a mark with a one-column ASCII twin; ASCII is chosen by `HEKMA_ASCII` (non-empty, not `0`), `TERM=dumb`, a locale whose codeset is not UTF-8 (`C` and `POSIX` included) or a zh/ja/ko locale (East-Asian ambiguous width); `HEKMA_ASCII=0` forces Unicode and an unset locale means Unicode.
ac3: Given PR 2.3a, then `hekma-engine` exposes `LimitUse`, `ScopeUsage`, `BudgetView::limit_uses()`, `limit_uses_with()` and `tightest()` as additive public API (cargo-semver-checks passes), ranking limits by share used, a zero ceiling tightest and the first on a tie.
ac4: Given PR 2.3b, then one 17-cell meter draws a budget in `agent list`, `ps`, `agent show` and `budget show`: cells round down (any use at least one, short of the limit at most nine), the percentage floors below the limit, reads 100% at it, rounds up past it and caps at `999+`; text colour below 80%, warn from 80%, bad from 100%; `over N` past the limit.
ac5: Given PRs 2.4a and 2.4b, then `agent list` and `ps` drop whole low-priority columns (named on stderr), keep ids, headers, numbers and meters whole above the 60-column card floor, print cards below it, show every column under `--wide`, use uppercase dim headers and right-aligned numbers, carry a count title (`▸ Fleet  3 agents · 1 running · 2 registered`), list the Fleet attention first, stay 80 columns when piped, and keep the `ps` count footer on stderr (D11); `docs/commands.md`'s fixed 80-column paragraph is superseded (D3).
ac6: Given PRs 2.5a and 2.5b, then `agent show`, `run show`, `budget show`, `policy show`, `binding show`, `proxy show`, `run keys`, `run retention` and `run sweep` print one label/value card whose values wrap and are never cut, a limits grid falls back to per-limit cards when it does not fit and keeps its `est. $` header, and `policy create` and `binding create` lead with a `✓` line.
ac7: Given PR 2.6, then the Usage Ledger note is one line shown in the human view only when no Rate is configured, its full text is in `agent list --help` and the docs, and nothing new prints on stderr after `--json`.
ac8: Given any `--json` command, then stdout is byte-identical and the exit code unchanged across `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `TERM=dumb`, the locale, `HEKMA_THEME` and `COLUMNS` (pinned by `tests/look_invariance_cli.rs`), and every dollar figure goes through `render_dollars*`.
