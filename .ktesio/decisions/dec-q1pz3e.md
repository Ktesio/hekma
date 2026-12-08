+++
id = "dec-q1pz3e"
kind = "decision"
title = "An agent's pause parks its Runs' calls at the metering proxy, except during a drain or a resume command"
created = "2026-12-08"
links = ["depends_on:dec-8gcj5g"]
supersedes = ["dec-fna04v"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/metering/proxy/forward.rs"]
tags = ["ruling", "enforcement", "docs-port"]
+++

Supersedes dec-fna04v to state the two exceptions Islam ruled afterwards, which did not supersede it. Checked at 8b0fbbc4.

Islam's ruling 2026-12-05, asked directly in the coordinating session (AskUserQuestion): pausing an agent ALSO parks every call its Runs make at the metering proxy until the agent is resumed, the same as an Operator hold, so nothing keeps spending behind a paused agent: not a Windows best-effort pause (the process keeps running), not a cooperative pause, not a helper outside the frozen process group, not a Run Key handed to another tool. It covers every Run the agent started, including Runs beneath an ended Run inside it (dec-8gcj5g).

Exceptions, ruled by Islam 2026-12-07:
1. A drain's calls are served: `hekma agent drain` stops new work but lets work in hand finish, model calls included (dec-f0szxp).
2. A cooperative resume lifts the parking just before the adapter's resume command runs, and parks again if the command fails (dec-yhymj0 and its successor).

An Operator's resume also overrides a budget `pause` that did pause the agent (dec-7j4gc0).
