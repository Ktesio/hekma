+++
id = "int-3pyrmr"
kind = "intent"
title = "Item 32: a resumed agent's answer says an Operator hold on its Run still parks its keyed calls"
created = "2026-12-12"
links = ["implements:dec-k64v8q"]
supersedes = ["int-fm79jv"]
paths = ["crates/hekma-engine/src/engine.rs"]
tags = ["runs", "status-done"]
+++

Problem: A resumed agent's answer is worded only from the agent's budget latch. An Operator `hold` on the agent's own Run still parks the calls made through the metering proxy with the Run's Run Key, since only `hekma release` deletes a hold, yet `hekma agent resume` answers `resumed` with no `still_parked`.

Acceptance checks:
ac1: `hekma agent resume <name>` (and `POST /v0/instances/{name}/resume`) over an agent whose own Run an Operator hold still parks answers a `still_parked` that names the hold, the Run and `hekma release <run-id>`.
ac2: The same holds for a resume through the agent's own Run id and in a Selector set (`POST /v0/runs/resume`).
ac3: With no hold standing, the answer is unchanged: the budget `pause` sentence alone, or no `still_parked`. With both, both are said.
ac4: docs/commands.md and docs/control-api.md say it, and CHANGELOG and RELEASE_NOTES say it with no planning ids; the unreleased CHANGELOG sentence that said an agent's own Run still words only the budget `pause` is corrected.
ac5: A reject, or a breach latched under `block`, refuses the agent's calls instead of parking them, so the resume's answer says nothing of them (neither the hold nor the budget `pause` sentence).
ac6: A refused resume of a running agent (exit 4, HTTP 409) says an Operator hold on its Run still parks its calls, beside the budget `pause` sentence or alone.
