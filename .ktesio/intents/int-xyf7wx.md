+++
id = "int-xyf7wx"
kind = "intent"
title = "hold, release, reject and reroute work on any Run whose calls reach the proxy"
created = "2026-12-10"
links = ["implements:int-bgkx2v"]
supersedes = ["int-ryzd95"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma/src/cli/hold.rs", "crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-conformance/fixtures/verb-depth.json"]
tags = ["runs", "bug", "status-done"]
+++

Problem: `hekma hold`, `release`, `reject` and `reroute` are refused on any Run with no wire path, even when its Run Key or Lease reaches the proxy and a pause or hold above it already parks its calls. A self-reported agent's own Run, its children and an endpoint-announced Run before its first call cannot be held or released by themselves. The sweep and the hold cascade already use the broader "reaches the proxy" test (wire path, Lease or an active Run Key); the gate did not. Islam ruled on 2026-12-09 (item 28.1): make it work. Review of the first build added: a hold must stay releasable when its key goes away (ac8), a hold applies to the Runs beneath (ac9), and a Run with no wire path is only reached for the calls made through the proxy (ac1, FR-7).

Acceptance checks:
ac1: Given a Run with no wire path whose only way to the proxy is an active Run Key (a child of a self-reported agent), when the Operator holds it, then a call made with that Run Key is parked at the proxy and releasing it lets the call through; every answer (CLI, Control API, set results) says that only the calls made through the proxy with its Run Key are held, and calls sent straight to a provider are not, and a release's `still_parked` is worded the same way.
ac2: Given the same Run, then `reject` refuses its next call at the proxy and `reroute` sends it to a named route.
ac3: Given an ended Run, or a Run that with every Run beneath it reaches the proxy by no wire path, no Lease and no active Run Key (an observed Run known only from its telemetry, a Run opened without a key, a Run whose key was revoked), then `hold`, `reject` and `reroute --via` are refused with a message that names which case it is and the way out (exit 4), by the act and by `--dry-run` alike; `--dry-run` also refuses a route that does not exist as the act does.
ac4: Given a paused self-reported agent, then `hekma release` on its own Run says the calls it makes through the proxy with its Run Key stay parked and names `hekma agent resume`, and `release` on a child inside it is refused naming the paused agent, whether or not the child has a key.
ac5: The verb x depth table, its tests and the conformance fixture say `qualified` for the `announced (no wire)` and `supervised (no wire)` columns, and the conformance test probes `announced (no wire)`.
ac6: docs/metering-proxy.md, docs/runs.md, docs/commands.md, docs/control-api.md, CHANGELOG.md, docs/RELEASE_NOTES.md and the PRD note say what the verbs act on, what is refused, and the observed-Run narrowing.
ac7: Enforcement code: fmt, clippy, targeted tests and check_docs pass.
ac8: Given a Run held through its Run Key, when the key is revoked while the Run stays held, then `release` and `reroute --off` still succeed (the Run is active again, the answer says nothing reaches the proxy now); only the verbs that start parking or refusing need a Run that reaches the proxy.
ac9: Given a Run opened without a key that has a Run beneath it that reaches the proxy, then `hold`, `reject` and `reroute --via` on it are accepted; with nothing reaching the proxy beneath it they are refused ("nor do those of any Run beneath it").
