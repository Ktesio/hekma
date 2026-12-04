+++
id = "int-ag8xnz"
kind = "intent"
title = "Docs and the --detach notice say what a detached agent survives; item-25 doc slips corrected"
created = "2026-12-04"
links = ["implements:dec-frg4th"]
supersedes = ["int-cag008"]
paths = ["docs", "crates/hekma/src/cli/agent.rs"]
tags = ["docs-port", "docs", "status-done"]
+++

Docs-port findings items 25–26 (Websites & Content re-run at main 284afd81): bug 2 ruled docs (dec-frg4th) plus the confirmed doc slips.

Acceptance:
- ac1: the --detach notice, `start --help`, the Control API start body docs and docs/commands.md say a detached agent survives a host crash or kill, and that a normal host stop ends it unless it runs in its own Shim with Handoff Mode on; a test pins the notice.
- ac2: control-api.md lists every family that carries `error.code` (auth on every route, calls, Policy, custody-refused start, sweep, events' four codes) and says any other refusal has none.
- ac3: hosting.md: a refused upgrade prints the host's reason; a stalled one points at the host's log (serve.log only for an auto-started host), and the stall message says so.
- ac4: CHANGELOG/RELEASE_NOTES/hosting.md no longer say the started notice "always names" detached agents.
- ac5: run-keys.md says the bypass list is re-composed within one poll of a binding, upstream or custody change.
- ac6: the held-child remedy names `hekma release <run-id>`, pinned by tests.
- ac7: the CHANGELOG's compacted-Run route note names the reconciliation exception.
