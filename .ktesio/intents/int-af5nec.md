+++
id = "int-af5nec"
kind = "intent"
title = "Item 31: the docs stop listing an observed Run among Runs with no Lease, and the Selectors changelog entry stops..."
created = "2026-12-11"
supersedes = ["int-jbt3br"]
paths = ["docs/commands.md", "docs/control-api.md", "CHANGELOG.md"]
tags = ["docs", "status-done"]
+++

...saying child calls cannot be held

Problem: docs/commands.md and docs/control-api.md list an `observed` Run among the Runs that reach the metering proxy by "no wire path, no Lease and no active Run Key", though an observed Run holds a Lease (a heartbeat, which the refusal does not count; docs/metering-proxy.md already says so). An older Unreleased CHANGELOG entry (Selectors on the lifecycle verbs) still says a child's lifecycle verbs act on calls "which Hekma cannot hold or reject yet", which the later hold, release, reroute and reject entry superseded. Docs-port item 31, points 3 and 4.

Acceptance checks:
ac1: docs/commands.md and docs/control-api.md say an observed Run is refused for having no wire path and no active Run Key, its Lease being only a heartbeat, and no longer list it among Runs with no Lease.
ac2: The Selectors CHANGELOG entry no longer says Hekma cannot hold or reject a child's calls.
ac3: python3 scripts/check_docs.py passes; no planning ids in user-facing text.
