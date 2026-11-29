+++
id = "int-eq1004"
kind = "intent"
title = "Story 21.3: Policies, the default Policy and the `warn` default (FR-60, FR-21, AD-7, AD-25)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `policies` table and the pure Policy-resolution function in the domain core: explicit limits first, most specific Selector per limit, ties to the tightest, then the default Policy; bound labels only; Caller limits apply only while tighter. (line 1450)
ac2: The stored, editable `default` Policy carries the default Breach Action (`warn`), the Scent-Check Mode seeded `off` until 22.3 decides Q9, and the model-keyed Rate table. (line 1453)
ac3: The upgrade migration writes `pause` for instances relying on the implicit default, with the store marker, the "kept on pause by upgrade" note and one `breach_default_upgraded` event; a malformed `breach_action` fails closed to `pause`. (line 1455)
ac4: A Policy Breach Action a Run's depth cannot execute falls back to `warn` plus an Anomaly; create / change reports the fallback count. (line 1458)
ac5: `hekma policy` and `/v0/policies` CRUD; every change is an event. (line 1460)
ac6: *(Readiness 2026-10-30.)* Policies follow the latest (PRD Q11 interim): a change re-resolves every matched open Run in the writer's next batch; lowering below usage breaches at once, raising re-arms. Resolved Policies join the published snapshot. (line 1461)
ac7: The upgrade write is crash-safe: a pending list in state.db first, idempotent `config.toml` writes under their locks, then markers, event and list cleared in one transaction; an unwritable config keeps `pause` through its marker (AD-7). (line 1464)
ac8: The spec records the Rate table's contents and model matching; a Policy Cost Cap on an unpriced model raises an Anomaly instead of staying silently inert. (line 1467)
ac9: Updates the agents-in-CI recipe and the dogfood lane to set `stop` explicitly and drops the "`pause` (the default)" wording (FR-47 amendment, NFR-7). (line 1469)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1449)
