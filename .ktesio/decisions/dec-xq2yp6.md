+++
id = "dec-xq2yp6"
kind = "decision"
title = "An agent's pause also parks its Runs' calls at the metering proxy"
created = "2026-12-05"
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/metering/proxy/forward.rs"]
tags = ["ruling", "enforcement", "docs-port"]
+++

Islam's ruling 2026-12-05 (relayed by the coordinator during the review of the agent-pause fix, PR #522): an agent's pause SHOULD also park its Runs' calls at the metering proxy, not only set them `held` and spare them from the sweep. Today the proxy parks a call only for an Operator `hold` or a breach latched under `pause`; an agent's pause acts on its process (SIGSTOP of the process group on Unix, best-effort on Windows where the process keeps running), so a call made with one of its Runs' keys from outside the stopped group, or under a best-effort pause, is forwarded. A separate PR will add the parking after PR #522 lands; until then the docs say the pause does not park calls.
