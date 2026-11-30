+++
id = "int-a9ra3c"
kind = "intent"
title = "19.4: Per-call records for Hosts"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 19.4: Per-call records for Hosts#2ddf9875"
+++

*(Amended 2026-10-30.)* Runs after Stories 22.1 and 23.1: the shared Metering Proxy emits the records into the calls store (AD-26, AD-27); this story is their Host read surface. For each proxied call: call id, run id, Control Depth, token id, disposition (pass or block until 23.4 lands) and hold end, status class, latency, model when present, tokens, sub-second timestamp. Never request or response content — the sentinel no-leak matrix is extended. Readable through the facade and the Control API.

Part of: Epic 19: Wire Governance for Hosts

Acceptance checks:
ac1: *(Amended 2026-10-30.)* Runs after Stories 22.1 and 23.1: the shared Metering Proxy emits the records into the calls store (AD-26, AD-27); this story is their Host read surface. (line 1313)
ac2: For each proxied call: call id, run id, Control Depth, token id, disposition (pass or block until 23.4 lands) and hold end, status class, latency, model when present, tokens, sub-second timestamp. (line 1315)
ac3: Never request or response content — the sentinel no-leak matrix is extended. (line 1318)
ac4: Readable through the facade and the Control API. (line 1319)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1312)
