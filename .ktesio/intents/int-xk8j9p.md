+++
id = "int-xk8j9p"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-46: OTLP telemetry export"
created = "2026-11-29"
supersedes = ["int-0bcfwj"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: With no collector endpoint configured, no export path exists: no dial, no payload, nothing leaves the machine (§6 default preserved) — enforced by test. (line 494)
ac2: Every exported dollar figure carries its estimate/reconciled label (FR-23, FR-45) as an attribute; no code path exports an unlabeled dollar amount. (line 496)
ac3: The exposition is versioned: metric names, types and attributes are a documented, semver'd surface; breaking changes follow the §7 deprecation path. (line 498)
ac4: Payloads contain no secrets and no request/response content — the FR-14/FR-43 sentinel no-leak matrix is extended to the export path. (line 500)
ac5: A failed or undeliverable export degrades visibly (diagnostic and counter) and never delays supervision or enforcement (NFR-1). (line 502)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
