+++
id = "int-2fx0f2"
kind = "intent"
title = "A refused resume of a running agent says what lifts the budget pause that parks its calls"
created = "2026-12-10"
links = ["implements:dec-r9yn40"]
supersedes = ["int-j3vt2e"]
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control", "crates/hekma/src/cli"]
tags = ["docs-port-findings", "cli", "status-done"]
+++

Problem: the docs said every `resume` of an agent whose budget `pause` could not pause it says its calls stay parked, but such an agent is `running` and its resume is refused (exit 4, HTTP 409) with no word of parking. Islam's ruling (dec-tfgtat, restated by dec-r9yn40 after review, docs-port findings item 28 item 2): the docs say "a resume that goes through says so", and the refusal itself names the parked calls and what lifts them. This restates int-f2yxaq with ac1 corrected: a latch still pending is lifted by pausing the agent and then resuming it, so only a latch the pause could not pause the agent for is one a resume cannot lift.

Acceptance checks:
ac1: Given `Engine::parked_when_resume_refused` and a `running` agent whose own Run holds a budget `pause` latch and whose calls can reach the proxy, then it returns a sentence naming the parked calls and what lifts them: where every parking latch could not pause the agent, `hekma budget set <name>` and that `hekma agent resume` cannot lift it; where every one is still pending, `hekma budget set <name>` or pausing the agent and then resuming it, with neither "could not pause" nor "cannot lift"; for a mix, only `hekma budget set <name>`. Its wording stays conditional where only the agent's Run Key reaches the proxy.
ac2: Given a `running` agent with no latch, a latch an Operator's resume already lifted (outcome `resumed`), an agent whose calls cannot reach the metering proxy, an agent that is no longer `running` when the hint is read, or a refusal that is not the running-resume transition, then it returns `None` and the refusal is unchanged.
ac3: Given `hekma agent resume <name>`, `hekma agent resume <run-id>` (with and without `--json`) or `hekma agent resume --selector` on such an agent, then the refusal still exits 4 and its text (stderr, or the `--json` row's `error.message`) names the parked calls and `hekma budget set`.
ac4: Given `POST /v0/instances/{name}/resume`, `POST /v0/runs/{id}/resume` or `POST /v0/runs/resume` on such an agent, then the answer is still `409` kind `conflict` with its `engine_error`, and `error.still_parked` and `error.message` carry the sentence; a refusal with no parking latch has no `still_parked` and its message is unchanged.
ac5: Given docs/commands.md, docs/metering-proxy.md, docs/control-api.md, CHANGELOG.md and docs/RELEASE_NOTES.md, then none says every resume says its calls stay parked, and none says a resume cannot lift a pending latch: a resume that goes through says so, a resume of a running agent is refused (exit 4, 409) and the refusal says what lifts the calls; fmt, clippy on the touched crates, the targeted tests and check_docs pass.
