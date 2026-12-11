+++
id = "int-9dtmje"
kind = "intent"
title = "Item 29: an Operator's stop or drain of a Run with no process ends it with cause stopped or drained"
created = "2026-12-11"
supersedes = ["int-tmzkm9"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control/routes.rs", "docs/runs.md"]
tags = ["docs-port-findings", "runs", "status-done"]
+++

Problem: `hekma agent stop` or `drain` on a Run that owns no process (and the Selector and Control API forms) rejects its calls and then closes it, so the Run's end cause reads `closed`: the same cause as a client closing its own Run. An auditor cannot tell "the job finished" from "an Operator stopped it" without reading the event before the end. Reported as docs-port item 29, point 7. Islam ruled on 2026-12-10: record `stopped` / `drained`.

Acceptance checks:
ac1: Given a Run with no process whose calls pass through the metering proxy, when it is stopped or drained by its id (CLI or `POST /v0/runs/{id}/stop|drain`), then its end cause is `stopped` or `drained`, on the Run's record and its `ended` event.
ac2: Given the Selector and set forms (`--selector`, `POST /v0/runs/stop|drain`), then every member ended by its own act records `stopped` or `drained`, and every member is still answered `stopped` or `drained`.
ac3: A Run beneath the stopped or drained one ends with cause `parent-ended` as before (including a member of the same set whose parent's turn came first); `parent-stopped` stays the cause of an agent's own process stop.
ac4: `hekma run close` and the close routes keep cause `closed`; `pause` and `resume` end nothing, and the engine refuses to end a Run for them.
ac5: docs/runs.md, docs/commands.md and docs/control-api.md name the causes; CHANGELOG.md, docs/RELEASE_NOTES.md and the deferred-work ledger carry a line; fmt, clippy, targeted tests and check_docs pass.
