+++
id = "int-9vmpe1"
kind = "intent"
title = "Item 30 docs: a raised ceiling does not resume a paused agent; observed Runs, refusals and a failed stop"
created = "2026-12-11"
supersedes = ["int-ae60pm"]
paths = ["docs/hosting.md", "docs/runs.md", "docs/control-api.md"]
tags = ["docs", "docs-port", "status-done"]
+++

Problem: docs-port item 30, points 1 and 4. The pages read as if raising the ceiling frees an agent a budget pause paused; runs.md, control-api.md, commands.md and set_disposition's doc comment still describe old behaviour for observed Runs, refusals and a failed stop.

Acceptance checks:
ac1: hosting.md, metering-proxy.md, announce.md, CHANGELOG and RELEASE_NOTES say a raised or cleared ceiling leaves an agent the budget paused paused, its calls parked until `hekma agent resume`.
ac2: runs.md, control-api.md, commands.md and the engine doc comment say what release does on an observed Run, what a refused hold names, and that a failed stop can leave a detached agent.
ac3: check_docs and fmt pass; no behaviour changes.
