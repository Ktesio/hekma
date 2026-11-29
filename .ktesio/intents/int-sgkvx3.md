+++
id = "int-sgkvx3"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-54: Bypass detection"
created = "2026-11-29"
supersedes = ["int-jnbk0y"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: A detected bypass shows as an Anomaly in `hekma ps` naming the Run and the provider host, and as an OTLP counter by provider host and allow-listed labels (the Run via exemplar, FR-59). (line 617)
ac2: For a `supervised (no wire)` Run, direct provider calls are expected: `hekma ps` carries an informational note naming the provider host (not an Anomaly) until key custody is turned on for it. (line 618)
ac3: Detection signals; on its own it never stops or pauses the Run. (line 619)
ac4: Where an OS gives no reliable signal, the CLI and docs say detection is unavailable on that OS; it never reports a Run as clean without having checked. (line 620)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
