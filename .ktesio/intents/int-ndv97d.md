+++
id = "int-ndv97d"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-46: OTLP telemetry export"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-46: OTLP telemetry export/#7beec054"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac142: FR-46: OTLP telemetry export — The Operator (or Host) can configure the Service Host to export engine metrics over OTLP to a collector endpoint they choose. Export is opt-in and disabled by default; payloads carry counters and gauges d... (line 488)
ac143: FR-46: With no collector endpoint configured, no export path exists: no dial, no payload, nothing leaves the machine (§6 default preserved) — enforced by test. (line 494)
ac144: FR-46: Every exported dollar figure carries its estimate/reconciled label (FR-23, FR-45) as an attribute; no code path exports an unlabeled dollar amount. (line 496)
ac145: FR-46: The exposition is versioned: metric names, types and attributes are a documented, semver'd surface; breaking changes follow the §7 deprecation path. (line 498)
ac146: FR-46: Payloads contain no secrets and no request/response content — the FR-14/FR-43 sentinel no-leak matrix is extended to the export path. (line 500)
ac147: FR-46: A failed or undeliverable export degrades visibly (diagnostic and counter) and never delays supervision or enforcement (NFR-1). (line 502)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 488)
