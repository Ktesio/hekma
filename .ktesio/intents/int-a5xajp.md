+++
id = "int-a5xajp"
kind = "intent"
title = "Deferred: Exporter health on the Control API"
created = "2026-12-02"
supersedes = ["int-1zbc5w"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Exporter health on the Control API 6c299645#a3b1e608"
+++

source_spec: spec-20-1-otlp-telemetry-export.md (three-layer review, 2026-10-25: exporter health surface) summary: Exporter health on the Control API — a /v0/telemetry (or fleet-shape) endpoint reporting the exporter's live state (configured endpoint, last delivery outcome, dropped-counter value, in-flight count) so an operator can see the export surface without reading stderr or the collector's side. evidence: the exporter's state lives only inside its task (crates/hekma-host/src/otlp/task.rs MetricState) and surfaces through notes + the hekma.otlp.dropped self-metric — no queryable surface exists; the Control API's mount order (exporter stops before/with the API) already gives the shutdown story. Trigger: an operator asks for exporter state without the collector path.

Deferred from: implementation of spec-20-1-otlp-telemetry-export (2026-10-25)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
