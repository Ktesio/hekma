+++
id = "dec-frg4th"
kind = "decision"
title = "A normal host stop ends detached agents; the docs and the --detach notice say so"
created = "2026-12-03"
paths = ["crates/hekma/src/cli/agent.rs", "crates/hekma/src/lib.rs", "docs/commands.md", "docs/hosting.md"]
tags = ["docs-port", "ruling", "handoff", "detach"]
+++

Islam's ruling 2026-12-03 (docs-port item 26, bug 2): keep the code. On SIGTERM/SIGINT the host's drain (Engine::shutdown) stops every live agent, detached ones included; a detached agent survives only a crash or a kill, or a normal stop when it runs in a Shim with Handoff Mode on (then it is released). Reproduced on main: no Shim → stopped; Shim without Handoff → stopped; Shim + Handoff on → released. Change: the `hekma agent start --detach` notice, the `start --detach` help, docs/commands.md and any other page that says a detached agent survives any host exit now say what really happens. Rejected option: make a normal stop leave detached agents running unwatched.
