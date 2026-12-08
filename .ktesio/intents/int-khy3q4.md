+++
id = "int-khy3q4"
kind = "intent"
title = "Pausing an agent parks its Runs' calls at the metering proxy; an Operator's resume overrides a budget cap that did..."
created = "2026-12-08"
links = ["implements:dec-fna04v", "implements:dec-f0szxp", "implements:dec-yhymj0", "implements:dec-7j4gc0"]
supersedes = ["int-n2jn9c"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/tests/metering_proxy.rs", "docs/metering-proxy.md"]
tags = ["enforcement", "docs-port", "status-done"]
+++

...pause it

Problem: an agent's pause acted on its process and set its Runs `held`, but the metering proxy forwarded their calls (ruled 2026-12-05, dec-fna04v). Review then ruled on 2026-12-07: a drain's calls are served (dec-f0szxp); a budget `pause` on an agent that cannot be paused parks its calls; a cooperative resume lifts the parking before its command (dec-yhymj0); and an Operator's resume overrides a budget cap that did pause the agent (the decision superseding dec-mrma6j), instead of leaving its calls parked.

Acceptance checks:
ac1: Given a supervised agent whose Runs call through the metering proxy, when the agent is paused, then a new non-exempt call attributed to its process-owning Run or to any Run inside it (by the Run route, or by a Run Key on any route, including another tool's binding, and including a Run beneath a Run that ended) is parked, not forwarded, and shows in that Run's `held_calls`; when the agent resumes, the parked calls leave in arrival order, are forwarded, and are recorded `pass` with `hold_end` `released`.
ac2: The parking holds whatever paused the agent, because the proxy reads the agent's process-owning Run from the published snapshot, so a host that adopts a paused agent parks from the first call it serves. A drain is the exception: while it runs, its cooperative pause parks nothing and the drain can complete (`completed: true`). A drain asked of a paused agent is refused and its calls stay parked.
ac3: A budget `pause` latched on the agent's own Run parks the calls of every Run inside the agent. Where it paused the agent (or the agent was already paused), an Operator's resume lifts the parking, durably across a host restart, and the sweep treats those Runs as any other. Where it could not pause the agent (unsupported, or the attempt failed), the calls stay parked whatever resumes, until the ceiling is raised or cleared, and the sweep spares those Runs. Nothing claims calls are parked at the proxy for an agent whose calls never reach it.
ac4: A cooperative resume stops parking just before it runs the adapter's resume command (the paused state, and a budget `pause` the resume overrides), without recording the agent running; when the command fails, new calls are parked again. Un-park marks are counted per agent.
ac5: Stopping a paused agent with calls parked answers each with `401 hekma_credential_revoked`, never a forward, recorded `hold` with `hold_end` `rejected`; a graceful host stop answers `503 hekma_hold_interrupted`.
ac6: Every path that leaves calls parked says so and what lifts it: a release (CLI text, `--json`, Control API `still_parked`), and a resume of an agent its budget could not pause (by name, run id, selector rows, and the Control API's instance and Run resume documents).
ac7: A paused agent's parked calls follow the hold's rules: the per-Run queue bound (`503 hekma_hold_full` past it); `GET`, `HEAD` and `OPTIONS` pass; a reject or a breach `block`/`stop` refuses first; per-call records use the existing `hold` disposition and `hold_end` values; the SM-7 audit records no action for a parked call.
ac8: The per-call read stays cheap: one owner lookup in the snapshot per call, no per-Run flag.
ac9: docs/metering-proxy.md and the pointers to it, docs/commands.md, docs/control-api.md, docs/architecture.md, CHANGELOG.md (including the one-way upgrade to schema 32) and docs/RELEASE_NOTES.md describe the behaviour; the item-27 ledger entry has its `resolved:` line.
ac10: Gates: fmt, clippy -D warnings, workspace tests, check_docs and coverage at or above 95% are green.
