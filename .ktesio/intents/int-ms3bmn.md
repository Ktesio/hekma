+++
id = "int-ms3bmn"
kind = "intent"
title = "Item 28 docs: an agent's budget pause lifts as it does, and a failed stop leaves an agent running"
created = "2026-12-10"
supersedes = ["int-jt96q3"]
paths = ["docs/hosting.md", "docs/metering-proxy.md", "docs/announce.md"]
tags = ["docs", "docs-port", "status-done"]
+++

Problem: docs/hosting.md, docs/metering-proxy.md and docs/announce.md say an agent's budget `pause` lasts "until a resume lifts it", but a latch recorded `unpaused` (the pause could not pause the agent) lifts only when the ceiling is raised or cleared. docs/hosting.md says a normal stop "left no agent running", but an agent whose stop failed survives it. Reported by Websites & Content as docs-port item 28, points 3 and 4, checked at 86b9cdd and again at cc2c7748.

Acceptance checks:
ac1: docs/hosting.md, docs/metering-proxy.md and docs/announce.md say a budget pause on an agent lifts on a resume of the paused agent or, where the budget could not pause the agent, on a raised or cleared ceiling.
ac2: docs/hosting.md says a normal stop stops every agent through the bounded ladder, and that a stop which fails prints `NOT stopped`, exits 0, can leave a detached agent for the next host to adopt; commands.md and troubleshooting.md stop saying a normal stop always ends every agent.
ac3: The two code comments naming "until a resume lifts it" say the same (comments only; no behaviour changes).
ac4: CHANGELOG.md and docs/RELEASE_NOTES.md carry a line; check_docs passes.
