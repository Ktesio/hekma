+++
id = "int-1zbc5w"
kind = "intent"
title = "Deferred: Exporter health on the Control API"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-1-otlp-telemetry...~4#62f8352a"
+++

source_spec: spec-20-1-otlp-telemetry-export.md (three-layer review, 2026-10-25: exporter health surface) summary: Exporter health on the Control API — a /v0/telemetry (or fleet-shape) endpoint reporting the exporter's live state (configured endpoint, last delivery outcome, dropped-counter value, in-flight count) so an operator can see the export surface without reading stderr or the collector's side. evidence: the exporter's state lives only inside its task (crates/hekma-host/src/otlp/task.rs MetricState) and surfaces through notes + the hekma.otlp.dropped self-metric — no queryable su...

Deferred from: Deferred from: implementation of spec-20-1-otlp-telemetry-export (2026-10-25)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
