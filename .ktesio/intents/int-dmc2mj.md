+++
id = "int-dmc2mj"
kind = "intent"
title = "Item 29: a Selector verb over Runs with no process says it acted on their model calls"
created = "2026-12-11"
links = ["implements:dec-vny56y"]
supersedes = ["int-0fwpsp"]
paths = ["crates/hekma-host/src/control", "crates/hekma/src/cli/lifecycle.rs", "docs/commands.md", "docs/control-api.md"]
tags = ["docs-port-findings", "runs", "bug", "status-done"]
+++

Problem: `hekma agent stop|pause|resume|drain --selector` over Runs with no process prints `Run <id> stopped (agent ?: ?)`, and its `--json` and Control API rows do not say that only the Run's model calls were acted on.

Acceptance checks:
ac1: Given a Selector pause, resume, stop or drain over Runs with no process, then each text row says its model calls were acted on (pause, stop and drain add that the process keeps running; resume adds nothing about a process), and the `--json` and Control API rows carry `acts_on: "calls"`.
ac2: Given a member of the set that another member's stop or drain ended first, then its row says the same as one acted on itself.
ac3: Given a Run that belongs to an agent, then its row names the agent, in text and as `agent` in the rows; and neither a set row nor the single-Run note claims the process keeps running unless that agent is `running`.
ac4: Given an agent verb that committed but whose agent could not be read back, then the row says the agent could not be read, never `?`, and carries no `acts_on`; a row that names nothing at all claims no agent.
ac5: Given `--dry-run` over a Run with no process, then its row says the verb would act on its model calls.
ac6: docs/commands.md, docs/control-api.md, docs/runs.md, CHANGELOG.md and docs/RELEASE_NOTES.md describe the rows; check_docs passes.
