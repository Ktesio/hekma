+++
id = "int-3enm1h"
kind = "intent"
title = "Story 19.4: Per-call records for Hosts"
created = "2026-11-30"
supersedes = ["int-4cxqhy"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 19: Wire Governance for Hosts.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: *(Amended 2026-10-30.)* Runs after Stories 22.1 and 23.1: the shared Metering Proxy emits the records into the calls store (AD-26, AD-27); this story is their Host read surface. (line 1313)
ac2: For each proxied call: call id, run id, Control Depth, token id, disposition (`pass` or `block` until 23.4 lands) and hold end, status class, latency, model when present, tokens, sub-second timestamp. (line 1315)
ac3: Never request or response content — the sentinel no-leak matrix is extended. (line 1318)
ac4: Readable through the facade and the Control API. (line 1319)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1312)
