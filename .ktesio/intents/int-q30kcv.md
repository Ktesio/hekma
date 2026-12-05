+++
id = "int-q30kcv"
kind = "intent"
title = "Pausing an agent parks its Runs' calls at the metering proxy"
created = "2026-12-05"
links = ["implements:dec-fna04v"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/tests/metering_proxy.rs", "docs/metering-proxy.md"]
tags = ["enforcement", "docs-port"]
+++

Problem: an agent's pause acted on its process (SIGSTOP of the process group on Unix, best-effort on Windows, or the adapter's cooperative pause) and set its Runs `held`, but the metering proxy parked a call only for an Operator `hold` or a breach latched under `pause` (`Disposition::effective`, read over the open chain by `RunSnapshot::disposition_over`). So a call made with one of a paused agent's Runs' Run Keys, or on its Run route, by anything the pause did not stop was forwarded and billed: on Windows the paused agent itself kept spending, and on every OS a helper outside the frozen process group, or another tool handed a Run Key, did too. Ruled 2026-12-05 (dec-fna04v): the pause also parks those calls, like an Operator hold, until the agent resumes.

Acceptance checks:
ac1: Given a supervised agent whose Runs call through the metering proxy, when the agent is paused, then a new non-exempt call attributed to its process-owning Run or to any Run inside it (by the Run route, or by a Run Key on any route, including another tool's binding) is parked, not forwarded, and shows in that Run's `held_calls`; when the agent resumes, the parked calls leave in arrival order, are forwarded, and are recorded `pass` with `hold_end` `released`.
ac2: The parking covers every Run the agent started, including one beneath a Run that ended while the agent was paused, and holds whatever paused the agent (an Operator pause, a budget pause, a cooperative pause, a best-effort pause where the process keeps running), because the proxy reads the agent's process-owning Run's `held` status from the published snapshot, not the process.
ac3: Stopping a paused agent with calls parked answers each with the refusal a held call gets when its Run ends (`401 hekma_credential_revoked`), never a forward, recorded `hold` with `hold_end` `rejected`; a graceful host stop answers `503 hekma_hold_interrupted`, as for any hold.
ac4: A paused agent's parked calls follow the hold's rules: the per-Run queue bound (`max_held_per_run`, default 32) answers `503 hekma_hold_full` past it; `GET`, `HEAD` and `OPTIONS` pass; an Operator reject or a breach `block`/`stop` still refuses first; per-call records use the existing `hold` disposition and `hold_end` values (no new value); the SM-7 audit records no action for a parked call.
ac5: The per-call read stays cheap: one owner lookup in the snapshot per call, no per-Run flag; the agent's pause and resume republish the owner's entry in the commit that changes it, so parked calls wake at the next 250 ms re-check.
ac6: docs/metering-proxy.md (`#agent-pause`, the reasons table, Reading the records), docs/announce.md, docs/runs.md and docs/commands.md (`hekma agent pause`) say the pause parks the calls, with no "yet" or "planned" wording left; CHANGELOG.md and docs/RELEASE_NOTES.md carry the Unreleased entry; the item-27 ledger entry gains its `resolved:` line.
ac7: Gates: fmt, clippy -D warnings, workspace tests, check_docs and coverage at or above 95% are green.
