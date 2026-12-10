+++
id = "dec-vny56y"
kind = "decision"
title = "A Selector lifecycle verb says what it acted on, and claims a running process only for a running agent"
created = "2026-12-10"
supersedes = ["dec-yg53ka"]
paths = ["crates/hekma-host/src/control", "crates/hekma/src/cli/lifecycle.rs"]
tags = ["docs-port-findings"]
+++

Islam's ruling (2026-12-10, docs-port findings item 29 point 1, option A): a Selector pause, resume, stop or drain over a Run with no process says what was acted on, `Run <id> stopped (its model calls; the process keeps running)`, and carries `acts_on: "calls"` in `--json` and the Control API, instead of `(agent ?: ?)`.

How it is applied:
- A Run that belongs to an agent names it, as the dry run does: `(agent demo; its model calls; ...)`.
- A `resume` releases calls and says nothing about a process: `(its model calls)`.
- For a Run inside an agent, `the process keeps running` is said only while that agent is `running` when the answer is printed (read after the act), in the set rows and in the single-Run note. A Run with no agent keeps the clause. The dry run never claims it.
- A Run ended by another member of the same set (`ended_by_the_set`) is answered as its own act on its calls would be.
- An agent verb that committed but whose read-back failed says the agent could not be read, and points at `hekma run show`. A row that names nothing at all (an older Service Host) points at `hekma run show` without naming an agent.
- The Control API adds `acts_on` and `agent` to a row (and to the single-Run answer) only where it carries no `instance`.
