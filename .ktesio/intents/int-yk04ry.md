+++
id = "int-yk04ry"
kind = "intent"
title = "Story 23.1: The shared Metering Proxy (FR-51, AD-26)"
created = "2026-11-29"
supersedes = ["int-j89rmr"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 23: Attach and Wire Control.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: One listener per data-path owner on a fixed port replaces the per-instance `ObservedListener`; supervised instances get its address through `metering.base_url`. (line 1577)
ac2: Identification order (Run Key, then binding), identity headers as hints, bindings with upstream origins, the labelled-binding Run and the single unattributed Run, the typed no-route error. (line 1579)
ac3: Per-call records and `open_calls` through a bounded channel to the store writer (never dropped silently); usage attributed at request time, dedup on call id. (line 1581)
ac4: Reads only the published snapshot: no engine mutex, no SQLite on the hot path; Run creation on a first call awaits the writer with a bound. (line 1583)
ac5: `proxy-wire v1` documented in `docs/` (PRD §7 item 6). (line 1585)
ac6: *(Readiness 2026-10-30.)* `hekma binding` and `/v0/bindings` create endpoint bindings (path prefix, upstream origin, bound labels, optional custodied key), their reroute routes and per-binding announce and proxy-access credentials; Operator bearer only; each change is an event (D3, AD-20). (line 1586)
ac7: Carries 19.2's `block` into the snapshot with the same response, so the fence never lapses. (line 1589)
ac8: Creates the calls store (AD-27) and its first producer. (line 1590)
ac9: Calls carrying a child's identity (Run Key or a hint beneath the parent's identity) are attributed to the child Run; calls without one stay on the parent. (line 1591)

Status: done (merged as 72193d99, PR #402)
Full text: _bmad-output/planning-artifacts/epics.md (line 1576)
