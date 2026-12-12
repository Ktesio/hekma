+++
id = "int-enj9yb"
kind = "intent"
title = "Hekma terminal output: colour, meters, tables, read commands, top"
created = "2026-12-12"
links = ["touches:int-rbm9yv"]
paths = ["crates/hekma/src/ui.rs"]
tags = ["cli-visual", "hekma-terminal"]
source = "Islam's goal of 2026-12-12 (go with your recommendations)"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Goal (Islam, 2026-12-12: "Apply the entire plan, go with your recommendations"): Hekma's terminal output tells the state of the fleet at a glance and without a second command. Line-mode output gets state colour, state marks, one budget meter and tables that drop whole columns instead of clipping cells; three new read commands (`status`, `why`, `events`) and `doctor` answer the questions an Operator asks first; and `hekma top` (FR-57, story 21.7) is a live fleet board over the Control API. `--json`, exit codes and the stdout/stderr split do not change. The design and phase plan are in `_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md`; the rulings D1 to D14 that bind it are the decisions tagged `hekma-terminal`.

Phases (0.13.0 unless noted): 0 records (this change); 1 colour only, no text change; 2 text shape (marks, meters, tables, cards, note diet); 3 read commands; 4 `hekma top` read-only (0.13.0 if the dependency proof clears early, otherwise 0.14.0); 5 `top` actions (0.14.0); 6 polish (structured errors, grouped help, logs, verb feedback with `--json`, doctor; 0.14.0); 7 later (0.15.0+).

Each PR of the goal carries its own intent linked `implements:` to this one, the four gates, a CHANGELOG entry and, for any change to human-visible output, real before and after captures at 80 and 120 columns in light and dark terminal themes.

Acceptance checks:
ac1: Given a human-readable table or card, then a state word is coloured by its meaning (`running` and `active` green; `paused`, `held`, `silent`, `stale` and `best-effort` amber; `failed` and an over-limit or anomaly red; `registered`, `stopped` and `ended` dim), the 16 ANSI colours are the default and the brand shades appear only with `HEKMA_THEME=brand` (D1), and every state also carries a mark with an ASCII twin so colour is never the only signal.
ac2: Given any `--json` command, then its stdout is byte-identical and its exit code unchanged across `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `HEKMA_THEME` and `COLUMNS=40/80/132`; the only stderr change is the removed usage note; the stdout/stderr split does not move (D9).
ac3: Given a budget, then one meter (`██████░░░░│   56%`, past the tick when over) draws the tightest limit the engine names, in tables, `show`, `budget show` and `top`; the CLI only draws it.
ac4: Given a table at 40, 80, 100, 120 and 132 columns, then whole low-priority columns drop (never clipped cells), headers are uppercase and dim, ids, headers and numbers are never clipped above the card floor, `est. $` is never lost, `--wide` shows every column, a card layout applies below the floor, piped output stays 80 columns (D3), and a table's title line carries its counts while the `ps` footer stays on stderr (D11).
ac5: Given `agent list`, `ps` and the verbs, then at most one conditional usage note prints, nothing prints after `--json`, a TTY gets one dim `next:` hint, a verb answers with its transition, and an error shows `error`, `why`, `fix` and its miette code with its exit number, the codes listed in `docs/output.md` as a stable public surface (D10).
ac6: Given `hekma status`, `why`, `events` and `doctor`, then each answers from the engine's own data, never starts a Service Host, and each `--json` document is versioned `schema_version: 1` and documented (D12); `events` is frozen NDJSON that exits 0 when the host shuts down.
ac7: Given `agent start`, `register`, `remove` and `send`, then `--json` ships first and the bare state word is removed one release later, so it stays in 0.13.0 (D7).
ac8: Given `hekma top` read-only, then it lists open Runs attention first with meters and marks, refreshes within 2 s of an event, reads the Control API and one SSE stream with a host and one read-only engine handle without, never starts a host on its own, refuses a non-TTY or `CI=true`, restores the terminal on exit and on panic, hides the log pane under `--read-only`, and shows the host's remaining keep-alive time on its Host tab (D2, D8).
ac9: Given an action in `top`, then anything that ends, parks or breaches a Run asks first and shows its blast radius, each action is bound to a `run_id` snapshot and re-checked on confirm, only `resume`, `release` and label edits act at once with an undo line, and no key pairs a harmless and a destructive action by case (D4).
ac10: Given NFR-8, then insta (dev) is approved now and PR 2.1 shows MSRV 1.96.1 and `cargo audit` clean when it adds it, and ratatui (through its own crossterm re-export) stands approved only if the PR 4.1a proof shows MSRV 1.96.1, `cargo audit`, a musl build, Windows, the stripped size delta and the 95% coverage gate all pass (D5); `--no-default-features` builds, lints and tests in CI so the non-`top` path does not rot.
ac11: Given tests, then `TestBackend` snapshots cover every `top` state at 120x32, 80x24, 60x20 and 40x12, an integration test shows `‖ paused` within 2 s of `agent pause` against a real `hekma serve`, and workspace line coverage stays at or above 95%.
ac12: Given attach (live agent I/O) and a remote `top --host https://...`, then attach is deferred until Islam decides AD-20's raw-output switch and is not built (D14); remote `top` trusts the webpki roots plus an optional `--ca-cert <file>` and no platform verifier (D13).

Status: open
