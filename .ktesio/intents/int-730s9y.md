+++
id = "int-730s9y"
kind = "intent"
title = "Deferred: docs/commands.md and docs/control-api.md said an observed Run reaches the proxy by no wire path, ..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Two doc pages listed an observed Run amon... 299de260#ded1f4a3"
+++

Two doc pages listed an observed Run among Runs with no Lease, and an older changelog entry outlived its fact. source_spec: docs-port findings item 31 (points 3 and 4, intent int-jbt3br) summary: docs/commands.md and docs/control-api.md said an observed Run reaches the proxy by no wire path, no Lease and no active Run Key, though it holds a heartbeat Lease; the Selectors CHANGELOG entry still said a child's calls cannot be held or rejected. evidence: read against gate() in crates/hekma-engine/src/domain/runs/dispositions.rs and the later hold, release, reroute and reject CHANGELOG entry. resolved: the pages state the observed exception as docs/metering-proxy.md does, and the entry points at the metering proxy. 2026-12-11

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at dbe434c8ac74
