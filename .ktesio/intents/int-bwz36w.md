+++
id = "int-bwz36w"
kind = "intent"
title = "Attach in hekma top: an agent's live input and output (story 21.7's attach part, deferred by D14)"
created = "2026-12-13"
links = ["touches:int-rmnxpv", "touches:dec-sft3qv", "touches:int-enj9yb"]
tags = ["hekma-terminal", "status-on-hold"]
source = "Split from story 21.7 at the v0.13.0 release prep, 2026-12-13"
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Goal: `hekma top` can attach to a supervised agent, showing its live output and sending it input, as story 21.7 (FR-57) asks in its ac2 ("hotkeys pause, stop, hold, raise a limit and attach") and ac4 (attach needs raw output over the Control API, which FR-41 allows only when explicitly enabled; record that switch and its authority in AD-20 first).

Why it is separate: everything else in story 21.7 shipped in v0.13.0 (the live board in #575, the action keys with confirmations and the remote `--host` in #576). Attach waits on a decision, not on code: ruling D14 (dec-sft3qv) defers it until Islam decides AD-20's raw-output switch, and nothing of it is built or drawn. docs/runs.md lists it as Planned.

Acceptance checks:
ac1: Given AD-20, then the raw-output switch and the authority that enables it are recorded as a decision before any attach code lands.
ac2: Given an attach key in `hekma top`, then it shows the agent's live output over the Control API only when that switch is on, sends input as `hekma agent send` does, confirms at least as strictly as the CLI verb (D4), and is off under `--read-only`, as the log pane is.
ac3: Given a host or build without the switch, then `top` says attach is not available and why, instead of a dead key.

Status: on-hold
