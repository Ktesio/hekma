+++
id = "dec-mrma6j"
kind = "decision"
title = "A budget pause on an agent's own Run parks its calls, whether or not the process can be paused"
created = "2026-12-07"
links = ["depends_on:dec-fna04v"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/store/runs_sqlite.rs"]
tags = ["ruling", "enforcement"]
+++

Islam's ruling 2026-12-07, asked directly by AskUserQuestion in the coordinating session ("park its calls"). A budget `pause` breach latched on the agent's own process-owning Run parks the calls of every Run inside the agent even when the adapter cannot pause it (pause unsupported: no `paused` transition ever happened, and the proxy left the owner's own breach-pause latch out of call parking, so the agent kept spending). The latch is what parks, so it holds until the ceiling is raised or cleared, also after `hekma agent resume` of a budget-paused agent. The sweep spares the parked Runs. Rejected: leaving a process-owning Run's `pause` latch to act on the process only.
