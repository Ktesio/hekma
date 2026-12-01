+++
id = "int-yee0v1"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-21: Cost Cap enforcement"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-21: Cost Cap enforcement/#f0ff13af"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac67: FR-21: Cost Cap enforcement — The Operator can set a Cost Cap per Agent Instance (per-run and cumulative scopes, same as FR-18); on breach, the Engine executes the Breach Action — a loud signal under warn, otherwise an action on the ... (line 268)
ac68: FR-21: In an integration test driving a mock Agent past its Cost Cap, the Breach Action executes in 100% of runs, and the latency from ledger-breach to the signal or action is ≤ the metering interval + 1s. [ASSUMPTION: latency placehol... (line 271)
ac69: FR-21: The Breach Action is configurable per Agent Instance among warn / pause / stop / block, with warn the ratified default; a breach always emits a loud signal (event, ps Anomaly, an OTLP counter when export is configured (FR-46), and... (line 272)
ac70: FR-21: On upgrade, every Agent Instance registered before the change that relied on the implicit default keeps pause, written into its config explicitly; a Breach Action set explicitly at any configuration layer is untouched, and only ne... (line 273)
ac71: FR-21: The default changes for programmatic registrations only in a semver-breaking Embedding Interface release, or at a Control API minor version under §7 item 4, each with a release note; every registration response and registration e... (line 274)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 268)
