+++
id = "int-9mkwm6"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-21: Cost Cap enforcement"
created = "2026-12-02"
supersedes = ["int-yee0v1"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-21: Cost Cap enforcement/#9877768f"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac67: FR-21: Cost Cap enforcement — The Operator can set a Cost Cap per Agent Instance (per-run and cumulative scopes, same as FR-18); on breach, the Engine executes the Breach Action — a loud signal under warn, otherwise an action on the Run's lifecycle or its calls. *(Amended 2026-10-30.)*
ac68: FR-21: In an integration test driving a mock Agent past its Cost Cap, the Breach Action executes in 100% of runs, and the latency from ledger-breach to the signal or action is ≤ the metering interval + 1s. [ASSUMPTION: latency placeholder.] (line 271)
ac69: FR-21: The Breach Action is configurable per Agent Instance among warn / pause / stop / block, with warn the ratified default; a breach always emits a loud signal (event, ps Anomaly, an OTLP counter when export is configured (FR-46), and a response header where the call passes through the Metering Proxy) whatever the action. *(Amended 2026-10-30; the default was pause until then.)* (line 272)
ac70: FR-21: On upgrade, every Agent Instance registered before the change that relied on the implicit default keeps pause, written into its config explicitly; a Breach Action set explicitly at any configuration layer is untouched, and only new registrations get warn. Each instance kept on pause this way carries a "kept on pause by upgrade" note in the Fleet listing (FR-4) and on each of its Runs wherever hekma ps lists them (human-readable and --json), until a Breach Action is set on it explicitly, and one event is emitted at upgrade. *(Ratified by Islam 2026-10-30.)* (line 273)
ac71: FR-21: The default changes for programmatic registrations only in a semver-breaking Embedding Interface release, or at a Control API minor version under §7 item 4, each with a release note; every registration response and registration event names the effective Breach Action, so a Host learns of the change before it applies. (line 274)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 268)
