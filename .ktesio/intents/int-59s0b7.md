+++
id = "int-59s0b7"
kind = "intent"
title = "Story 21.2: Runs as first-class entities (FR-49, FR-43, AD-25)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Run registry beside `Supervisor`; `runs`, `run_labels` (bound | caller source), `run_identities` tables; ULID run ids (`run_` prefix), legacy ids still valid. (line 1427)
ac2: Every supervised start projects a `supervised` Run; a Restart Policy relaunch keeps the Run; Run Status and Anomalies are stored, projected from Lifecycle State per the AD-15 amendment. (line 1429)
ac3: Child Runs replace Task (19.3): open/close through the facade and the Control API; usage rows carry the hosting instance; ancestor rollups; cascade on `stop`/`pause` of the process-owning Run. (line 1431)
ac4: Depth changes keep the run id and emit an event; new event families for Runs. (line 1433)
ac5: The verb × Control Depth table is a conformance-tested fixture, filled in as later stories enable each cell. (line 1434)
ac6: *(Readiness 2026-10-30.)* The instance `labels` config key (a map merged per key across the FR-11 layers; no invocation override) gives supervised Runs their bound labels (D3, AD-25). (line 1436)
ac7: Builds the snapshot publisher (AD-25) with the Run index; 21.3 adds resolved Policies to it. (line 1438)
ac8: Child Runs here are registry, rollup and cascade bookkeeping, tested with synthetic run-attributed usage; a Host-opened child is `announced` with no Lease until 23.2; before 23.4 a `parent-paused` cascade records Run Status `held` with its cause. Attributed calls to a child land in 23.1. (line 1439)
ac9: The spec writes the Run Status transition table for supervised and child Runs and the set/clear rule for each Anomaly; the upgrade backfills the live run as a `supervised` Run with its legacy id and historical ids as `ended` Runs; a release note says per-run budgets no longer reset on a crash relaunch. (line 1443)
ac10: Ancestor ceilings extend the Governance Vectors additively with a `vectors_version` bump. (line 1447)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1426)
