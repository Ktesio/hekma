+++
id = "dec-7j4gc0"
kind = "decision"
title = "An Operator's resume overrides a budget pause that paused the agent; one that could not pause it still parks its calls"
created = "2026-12-07"
links = ["depends_on:dec-fna04v"]
supersedes = ["dec-mrma6j"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/supervisor/commit.rs"]
tags = ["ruling", "enforcement", "schema"]
+++

Islam's ruling 2026-12-07, asked directly by AskUserQuestion in the coordinating session ("Resume overrides the cap"). A budget `pause` breach latched on the agent's own Run parks the calls of every Run inside the agent. For an agent the budget pause actually paused, an Operator's resume (by name, run id, selector or the Control API) means "go ahead and spend", as before: it lifts the parking and the calls flow, while the latch stays on record. Only an agent the budget pause could NOT pause (pause unsupported, or the attempt failed) keeps its calls parked until the ceiling is raised or cleared. This narrows dec-mrma6j ("park its calls"), which stands for the second case; it superseded the part of dec-mrma6j that kept calls parked after `hekma agent resume` of a budget-paused agent.

How it is known, durably (schema v32, `run_latches.pause_outcome`): the supervisor marks a latch `unpaused` when its pause attempt fails and the agent was not already paused; the resume's own transition job marks the agent's other pause latches `resumed` (a detached agent released awake by the engine is no Operator's resume). Both survive a host restart and adoption, and go with the latch when a raise or clear removes it. Rejected: deriving it from the lifecycle log (transition and latch times have one-second precision, so their order is not decidable), and deleting the latch on resume (it would fire again at the next usage event).
