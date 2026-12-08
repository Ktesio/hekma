+++
id = "int-gmt9p5"
kind = "intent"
title = "Pausing an agent parks its Runs' calls at the metering proxy; a drain, a resume command and a release say where it..."
created = "2026-12-07"
links = ["implements:dec-fna04v", "implements:dec-f0szxp", "implements:dec-mrma6j", "implements:dec-yhymj0"]
supersedes = ["int-q30kcv"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/tests/metering_proxy.rs", "docs/metering-proxy.md"]
tags = ["enforcement", "docs-port"]
+++

...does not

Problem: an agent's pause acted on its process (SIGSTOP of the process group on Unix, best-effort on Windows, or the adapter's cooperative pause) and set its Runs `held`, but the metering proxy parked a call only for an Operator `hold` or a breach latched under `pause`, so a call made for a paused agent by anything the pause did not stop was forwarded and billed (ruled 2026-12-05, dec-fna04v). Review then found three ways the parking was wrong or missing (ruled 2026-12-07): a drain's own cooperative pause parked the work it was meant to let finish (dec-f0szxp); a budget `pause` on an agent that cannot be paused parked nothing (dec-mrma6j); a cooperative resume command that needs a model call was parked and timed out (dec-yhymj0). And `hekma release` reported success while the calls stayed parked.

Acceptance checks:
ac1: Given a supervised agent whose Runs call through the metering proxy, when the agent is paused, then a new non-exempt call attributed to its process-owning Run or to any Run inside it (by the Run route, or by a Run Key on any route, including another tool's binding, and including a Run beneath a Run that ended) is parked, not forwarded, and shows in that Run's `held_calls`; when the agent resumes, the parked calls leave in arrival order, are forwarded, and are recorded `pass` with `hold_end` `released`.
ac2: The parking holds whatever paused the agent, because the proxy reads the agent's process-owning Run from the published snapshot, not the process, so a host that adopts a paused agent parks from the first call it serves. A drain is the exception: while it runs, its cooperative pause parks nothing, the work in hand's calls are served, and the drain can complete (`completed: true`). A drain asked of a paused agent is refused and its calls stay parked.
ac3: A budget `pause` latched on the agent's own Run parks the calls of every Run inside the agent, whether or not the adapter can pause the process, and also after a `resume`, until the ceiling is raised or cleared; the sweep spares those Runs and they restart their idle window when it lifts; `hekma agent resume` says the calls stay parked.
ac4: A cooperative resume stops parking the agent's calls just before it runs the adapter's resume command, without recording the agent running; when the command fails, new calls are parked again.
ac5: Stopping a paused agent with calls parked answers each with `401 hekma_credential_revoked`, never a forward, recorded `hold` with `hold_end` `rejected`; a graceful host stop answers `503 hekma_hold_interrupted`.
ac6: A release that leaves the calls parked says so and what lifts it (`hekma agent resume <agent>`, the budget ceiling, or the Run above), in the CLI text, in `--json` and in the Control API (`still_parked`); it never reads "already released" over parked calls.
ac7: A paused agent's parked calls follow the hold's rules: the per-Run queue bound (`503 hekma_hold_full` past it); `GET`, `HEAD` and `OPTIONS` pass; a reject or a breach `block`/`stop` refuses first; per-call records use the existing `hold` disposition and `hold_end` values; the SM-7 audit records no action for a parked call.
ac8: The per-call read stays cheap: one owner lookup in the snapshot per call, no per-Run flag; pause and resume republish the owner's entry in the commit that changes it, so parked calls wake at the next 250 ms re-check.
ac9: docs/metering-proxy.md, docs/announce.md, docs/runs.md, docs/commands.md, docs/hosting.md, docs/architecture.md and docs/control-api.md describe the behaviour, including that a call already forwarded completes and is billed, that a long pause fills the 32-call queue, and that a relaunch unparks; CHANGELOG.md and docs/RELEASE_NOTES.md carry the Unreleased entry; the item-27 ledger entry has its `resolved:` line.
ac10: Gates: fmt, clippy -D warnings, workspace tests, check_docs and coverage at or above 95% are green.
