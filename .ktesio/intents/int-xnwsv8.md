+++
id = "int-xnwsv8"
kind = "intent"
title = "hekma top, read-only (C5): board, live host source over SSE, tabs, Run detail, burn rate"
created = "2026-12-13"
links = ["implements:int-rbm9yv", "implements:int-enj9yb"]
supersedes = ["int-y10ack"]
paths = ["crates/hekma/src/top", "crates/hekma/src/cli/sse.rs", "crates/hekma/src/cli/events.rs", "crates/hekma/tests/top_cli.rs", "docs/top.md"]
tags = ["hekma-terminal", "cli", "status-done"]
+++

Goal: `hekma top`, read-only (the terminal plan's C5: Phase 4 PRs 4.1a, 4.1b, 4.2, 4.3, 4.4 and the burn rate), a module of the CLI behind the default-on `top` cargo feature (D2) on synchronous ratatui through its own crossterm re-export (D5). It reads only: no action keys (C6 adds them), never starts a host, exempt from --json, --dry-run and --yes (D6). It meets story 21.7's ac1 for the read side; ac2 to ac4 stay open under int-rbm9yv.

Acceptance checks:
ac1 (4.1a): Given the new dependency, then the PR body shows `cargo +1.96.1 check`, `cargo audit` (no vulnerability; unsound and unmaintained warnings listed), the static musl build and Windows green in CI, the stripped size delta of hekma, and coverage; the embed-clean audit asserts no manifest names crossterm's `event-stream` and the CLI declares no direct crossterm; CI builds, lints and tests `-p hekma --no-default-features`.
ac2 (4.1b): Given no Service Host, then the board reads through Engine::open_read_only every 2 s (never opening state.db itself), sorts attention first, keeps the selection by Run id, draws marks and meters, and has empty, loading, too-small (<60x12) and narrow (60-79 cards) states; it refuses unless stdin and stdout are terminals and under CI=true (exit 2, naming `hekma ps --json` and `hekma events`), restores the terminal on exit and on panic, and the docs say `reset` recovers after SIGTERM or SIGHUP.
ac3 (4.2): Given a host, then find() never starts one; it reads /v0/runs (exceptions in full, then the healthy Runs paged), /v0/fleet and one /v0/events stream with a kinds filter; events batch into at most 4 re-reads a second with a full read every 2 s; lag re-reads, Last-Event-ID resumes, a 409 cursor re-reads and resubscribes, a 401 re-reads control.json once, the export cursor is never acknowledged; a host appearing or going away switches the source by control.json; banners show no host, connecting and host lost with the data's age; a silent stream (45 s, three keep-alives) reads as lost in `top` and in `hekma events`.
ac4 (4.3): Given tabs 2 to 5, then Fleet, Policies (polled /v0/policies), Calls and Host read their documents, and the Host tab shows how long open streams hold an auto-started host (D8).
ac5 (4.4): Given `enter` on a Run, then the detail shows the budget meters, usage, the Run's events and a local log pane titled "read from this machine's disk" that --read-only hides; a compacted Run (410) or one that ends while open shows a banner.
ac6 (burn rate): Given ?include=rate (or the engine's read), then the board and detail show `≈ N tok/s, 60 s average` and `—` otherwise; a host listing no features (0.12) shows those parts unavailable, never guessed.
ac7: Given every state, then insta snapshots pin it at 120x32, 80x24, 60x20 and 40x12; model tests replay recorded event sequences; one integration test against a real `hekma serve` sees a paused agent as `‖ paused` within 2 s; docs/top.md, README, docs/commands.md and the CHANGELOG describe it.

Status: done
