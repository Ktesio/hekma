+++
id = "dec-jshg8p"
kind = "decision"
title = "The sweep never takes a Run whose calls are paused or held; a Run that cannot call a model is not covered"
created = "2026-12-08"
links = ["depends_on:dec-8gcj5g"]
supersedes = ["dec-y3pvrs"]
paths = ["crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/runs", "crates/hekma-engine/src/metering", "docs/announce.md", "docs/runs.md", "docs/metering-proxy.md"]
tags = ["docs-port", "ruling", "sweep", "enforcement"]
+++

Supersedes dec-y3pvrs on its scope. Islam's ruling 2026-12-08, asked directly by AskUserQuestion ("Yes, exception"): sweep protection covers Runs that can call a model. A Run that can never reach the metering proxy (no wire path, no Lease and no active Run Key) has no call a hold or a budget `pause` could park, so beneath one it is not set `held` and is swept as usual. Checked at 8b0fbbc4.

Islam's ruling 2026-12-03 (docs-port item 25) otherwise stands: a pause or hold set by an Operator or a budget stays until someone lifts it. The sweep skips such Runs under a hold or breach-`pause` latch on themselves or an ancestor; a hold cascades to the open Runs beneath it, and the pause cascade includes silent children. Enforcement code takes the AI-55 two-pass review. Rejected: document that only `held` protects a Run.

As built and documented (docs/announce.md "Held Runs"):
- An Operator hold stops at an ended Run (dec-8gcj5g, ruled 2026-12-05).
- A supervised agent's pause covers every open Run inside it, whatever it can reach and even beneath an ended Run.
- A budget `pause` latched on an agent's own Run covers the Runs inside the agent that can reach the proxy, even beneath an ended Run, until an Operator's resume of the agent it paused lifts it (dec-7j4gc0).
