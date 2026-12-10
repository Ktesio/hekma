+++
id = "dec-tfgtat"
kind = "decision"
title = "A refused resume of a running agent says what its budget pause still parks"
created = "2026-12-09"
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control", "crates/hekma/src/cli"]
tags = ["docs-port-findings"]
+++

Islam's ruling (2026-12-09, docs-port findings item 28 item 2): fix the docs that say "every resume says so" (a resume that goes through says so; a resume of a still-`running` agent is refused, exit 4 / HTTP 409), AND make the refusal itself say so. When the refused resume is of a `running` agent whose own Run holds a budget `pause` latch that still parks its calls (the same test `Engine::parked_after_resume` uses: a latch not lifted by an Operator's resume, on an agent whose calls can reach the proxy), the refusal names the parked calls and says `hekma budget set` lifts it and `hekma agent resume` cannot. `Engine::parked_when_resume_refused` is the one predicate; the Control API carries the sentence as `error.still_parked` (and in `error.message`) on the 409, in every route (instance resume, Run resume, and each member of a Selector resume); the CLI appends it to its exit-4 diagnostic. Any other refusal, and a `running` agent with no parking latch (including one whose latch an Operator's resume lifted), is unchanged. Wording stays conditional where only the agent's Run Key reaches the proxy, as on the success path.
