+++
id = "int-n64eqj"
kind = "intent"
title = "hold, release, reject and reroute work on any Run whose calls reach the proxy"
created = "2026-12-09"
links = ["implements:int-bgkx2v"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma/src/cli/hold.rs", "crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-conformance/fixtures/verb-depth.json"]
tags = ["runs", "bug"]
+++

Problem: `hekma hold`, `release`, `reject` and `reroute` are refused on any Run with no wire path, even when its Run Key or Lease reaches the proxy and a pause or hold above it already parks its calls. A self-reported agent's own Run, its children and an endpoint-announced Run before its first call cannot be held or released by themselves. The sweep and the hold cascade already use the broader "reaches the proxy" test (wire path, Lease or an active Run Key); the gate did not. Islam ruled on 2026-12-09 (item 28.1): make it work.

Acceptance checks:
ac1: Given a Run with no wire path whose only way to the proxy is an active Run Key (a child of a self-reported agent), when the Operator holds it, then a call made with that Run Key is parked at the proxy, and releasing it lets the call through.
ac2: Given the same Run, then `reject` refuses its next call at the proxy and `reroute` sends it to a named route; each verb is accepted wherever the Run reaches the proxy.
ac3: Given a Run that is ended, or reaches the proxy by no wire path, no Lease and no active Run Key, then every verb is refused with an accurate message (exit 4), by the act and by `--dry-run` alike.
ac4: Given a paused self-reported agent, then `hekma release` on its own Run says its calls stay parked and names `hekma agent resume`, and `release` on a child inside it is refused naming the paused agent, also when the child's only way to the proxy is its Run Key.
ac5: The verb x depth table, its tests and the conformance fixture say the new behaviour for the `announced (no wire)` and `supervised (no wire)` columns, and the conformance test probes the `announced (no wire)` cell.
ac6: docs/metering-proxy.md, docs/runs.md, docs/commands.md, docs/control-api.md, CHANGELOG.md and docs/RELEASE_NOTES.md say hold and release work on any Run whose calls reach the proxy, and what is refused.
ac7: Enforcement code: fmt, clippy, targeted tests and check_docs pass.
