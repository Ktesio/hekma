+++
id = "int-f2yxaq"
kind = "intent"
title = "A refused resume of a running agent says what its budget pause still parks"
created = "2026-12-09"
links = ["implements:dec-tfgtat"]
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control", "crates/hekma/src/cli"]
tags = ["docs-port-findings", "cli"]
+++

Problem: the docs say every `resume` of an agent whose budget `pause` could not pause it says its calls stay parked. A resume that goes through does, but the agent such a pause could not pause is still `running`, and resuming a running agent is refused at the transition gate (exit 4, HTTP 409) with no word about the parked calls. Islam's ruling (dec-tfgtat, docs-port findings item 28 item 2): the docs say "a resume that goes through says so", and the refusal itself names the parked calls and what lifts them.

Acceptance checks:
ac1: Given `Engine::parked_when_resume_refused` and a `running` agent whose own Run holds a budget `pause` latch that could not pause it (or is still pending) and whose calls can reach the proxy, then it returns a sentence naming the parked calls, `hekma budget set <name>`, and that `hekma agent resume` cannot lift it; its wording stays conditional where only the agent's Run Key reaches the proxy.
ac2: Given a `running` agent with no latch, a latch an Operator's resume already lifted (outcome `resumed`), an agent whose calls cannot reach the proxy, or a refusal that is not the running-resume transition, then it returns `None` and the refusal is unchanged.
ac3: Given `hekma agent resume <name>`, `hekma agent resume <run-id>` (with and without `--json`) or `hekma agent resume --selector` on such an agent, then the refusal still exits 4 and its text (stderr, or the `--json` row's `error.message`) names the parked calls and `hekma budget set`.
ac4: Given `POST /v0/instances/{name}/resume`, `POST /v0/runs/{id}/resume` or `POST /v0/runs/resume` on such an agent, then the answer is still `409` kind `conflict` with its `engine_error`, and `error.still_parked` and `error.message` carry the sentence; a refusal with no parking latch has no `still_parked` and its message is unchanged.
ac5: Given docs/commands.md, docs/metering-proxy.md, docs/control-api.md, CHANGELOG.md and docs/RELEASE_NOTES.md, then none says every resume says its calls stay parked: a resume that goes through says so, a resume of a running agent is refused (exit 4, 409) and the refusal says so when a budget `pause` parks its calls; fmt, clippy on the touched crates, the targeted tests and check_docs pass.
