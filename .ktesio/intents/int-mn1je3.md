+++
id = "int-mn1je3"
kind = "intent"
title = "Story 21.5: `hekma ps` and Run listing (FR-50)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `hekma ps`: run id or name, CONTROL column, Run Status, Anomalies, labels with source, usage and headroom; human-readable and `--json`. (line 1485)
ac2: Exception-first default view (Anomaly, `held`, `silent`, `stale`, plus `ended` Runs with an Anomaly inside the retention window); `--all`. (line 1487)
ac3: Keyset paging with `--limit` / `--cursor`; `/v0/runs` with the same `selector`, `limit`, `cursor`; SSE frames gain `id: <outbox seq>` and a server-side `selector`. (line 1489)
ac4: Reads come from rollups and indexes only; first page < 1 s at the benchmark sizes available. (line 1491)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1484)
