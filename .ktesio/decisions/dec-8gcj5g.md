+++
id = "dec-8gcj5g"
kind = "decision"
title = "An agent's pause holds the Runs beneath it even through an ended Run"
created = "2026-12-05"
paths = ["crates/hekma-engine/src/domain/runs"]
tags = ["docs-port", "ruling", "enforcement"]
+++

Islam's ruling 2026-12-05 (docs-port item 27, R1): change the code. The hold/pause chain stops at the first ended ancestor (held_ancestor, the snapshot chain, PARKED_RUNS_SQL) — right for an Operator hold on a Run that ended (its children are freed). But a paused AGENT's pause must keep holding every Run it started: pause agent A with child B and grandchild C; B closes while A is paused; C went back to `active` and its calls passed, and it could be swept or released. Now the agent-pause walk continues through ended Runs to the process-owning Run (an Operator hold on an ended Run still stops there). Rejected: document that a closed Run cuts the agent's pause.
