+++
id = "int-fhqp0e"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-54: Bypass detection"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-54: Bypass detection/#0768db88"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac199: FR-54: Bypass detection — Hekma flags a supervised Run that reaches a known model provider directly instead of through the Metering Proxy.
ac200: FR-54: A detected bypass shows as an Anomaly in hekma ps naming the Run and the provider host, and as an OTLP counter by provider host and allow-listed labels (the Run via exemplar, FR-59). (line 617)
ac201: FR-54: For a supervised (no wire) Run, direct provider calls are expected: hekma ps carries an informational note naming the provider host (not an Anomaly) until key custody is turned on for it. (line 618)
ac202: FR-54: Detection signals; on its own it never stops or pauses the Run. (line 619)
ac203: FR-54: Where an OS gives no reliable signal, the CLI and docs say detection is unavailable on that OS; it never reports a Run as clean without having checked. (line 620)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 614)
