+++
id = "int-gkezse"
kind = "intent"
title = "Colour lifecycle states, Run statuses and capability levels in tables"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-w94a6r"]
paths = ["crates/hekma/src/ui.rs"]
tags = ["cli-visual", "hekma-terminal", "status-done"]
+++

Plan PR 1.1 of the terminal goal (int-enj9yb, phase 1: colour only, no text change). `ui::status_label` matched whole strings left over from the retired skills manager (`installed`, `missing`, `not locked`, `orphaned`), so every state word the CLI prints today (`running`, `paused`, `held`, `failed`…) rendered plain. It now matches the first whitespace-delimited word and colours it by its meaning in the terminal's own 16 ANSI colours (D1).

Acceptance checks:
ac1: Given a STATUS or State cell or a capability level in `agent list`, `agent show`, `agent register` or `ps`, then `running`, `active` and `guaranteed` are green; `paused`, `held`, `silent`, `stale` and `best-effort` are yellow; `failed` is red; `registered`, `stopped`, `ended` and `unsupported` are dim; `starting`, `stopping` and any other word stay plain text.
ac2: Given a cell with more than the state word (`held (3 calls, oldest 12s)`), then its first word picks the colour and the whole text keeps it.
ac3: Given colour off (piped, `NO_COLOR`), then every cell's text is byte-identical to before; only ANSI is added, and `--json` and exit codes are untouched.
ac4: Given the tests, then they pass a forced `console::Style` (`force_styling`) and never toggle colour process-wide, so the colour-off width tests stay stable under `cargo test`'s parallel threads.
ac5: Given the skills-manager words, then no caller uses them, so they and their test are removed.
