+++
id = "asm-19rt1e"
kind = "assumption"
title = "The agent's own launch Run Key counts as a route to the proxy, with conditional wording when it is the only one"
created = "2026-12-08"
links = ["depends_on:int-n2jn9c"]
supersedes = ["asm-4bdsyg"]
paths = ["crates/hekma-engine/src/store/run_store_sqlite.rs", "docs/metering-proxy.md"]
tags = ["enforcement"]
confidence = 0.85
leash = 2
+++

The agent's own launch Run Key counts as a way to the metering proxy. Where that key is the only route, Hekma says conditionally that calls the agent makes through the proxy, with its Run Key included, are parked, and names hekma budget set as the way out; where a route is known, or any Run inside the agent reaches the proxy, it states the parking as fact. A failed read of the route gets the conditional wording. Replaces the earlier choice to ignore the launch key, which review showed could park a self-reported agent's calls with nothing said (PR 524).
