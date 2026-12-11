+++
id = "int-a393wq"
kind = "intent"
title = "Deferred: where nothing reaches the proxy, release and reroute --off said an observed Run has no Lease, tho..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A release's qualifier misdescribed an obs... 7c837c33#5a00d3c5"
+++

A release's qualifier misdescribed an observed Run and a Run with no key of its own. source_spec: docs-port findings item 31 (point 2, intent int-6cv5ce) summary: where nothing reaches the proxy, release and reroute --off said an observed Run has no Lease, though it holds a heartbeat Lease, and told a Run that never held a Run Key that a parked call was made with a key since revoked. evidence: a_release_where_nothing_reaches_the_proxy_says_what_the_run_holds failed on the telemetry Run's qualifier. resolved: the qualifier calls an observed Run's Lease a heartbeat and, for a Run that never held a key, says a parked call can only be one a Run beneath it made. 2026-12-11

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at dbe434c8ac74
