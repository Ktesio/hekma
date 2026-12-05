+++
id = "dec-fna04v"
kind = "decision"
title = "An agent's pause also parks its Runs' calls at the metering proxy"
created = "2026-12-05"
supersedes = ["dec-xq2yp6"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/metering/proxy/forward.rs"]
tags = ["ruling", "enforcement", "docs-port"]
+++

Islam's ruling 2026-12-05, asked directly in this session (AskUserQuestion, 2026-12-05): pausing an agent ALSO parks every call its Runs make at the metering proxy until the agent is resumed, the same as an Operator hold, so nothing keeps spending behind a paused agent: not a Windows best-effort pause (the process keeps running), not a cooperative pause, not a helper outside the frozen process group, not a Run Key handed to another tool. Before this, the proxy parked a call only for an Operator `hold` or a breach latched under `pause`; an agent's pause acted on its process (SIGSTOP of the process group on Unix, best-effort on Windows) and set its Runs `held`, and their calls were forwarded. It covers every Run the agent started, including Runs beneath an ended Run inside it (the hold walk ruling dec-8gcj5g). Supersedes dec-xq2yp6, which recorded the same substance but wrongly said the ruling was relayed by the coordinator.
