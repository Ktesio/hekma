+++
id = "int-g7dt9p"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-21: Cost Cap enforcement"
created = "2026-11-29"
supersedes = ["int-d0zms7"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: In an integration test driving a mock Agent past its Cost Cap, the Breach Action executes in 100% of runs, and the latency from ledger-breach to the signal or action is ≤ the metering interval + 1s. `[ASSUMPTION: latency placeholder.]` (line 271)
ac2: The Breach Action is configurable per Agent Instance among `warn` / `pause` / `stop` / `block`, with `warn` the ratified default; a breach always emits a loud signal (event, `ps` Anomaly, an OTLP counter when export is configured (FR-46), and a response header where the call passes through the Metering Proxy) whatever the action. *(Amended 2026-10-30; the default was `pause` until then.)* (line 272)
ac3: On upgrade, every Agent Instance registered before the change that relied on the implicit default keeps `pause`, written into its config explicitly; a Breach Action set explicitly at any configuration layer is untouched, and only new registrations get `warn`. Each instance kept on `pause` this way carries a "kept on pause by upgrade" note in the Fleet listing (FR-4) and on each of its Runs wherever `hekma ps` lists them (human-readable and `--json`), until a Breach Action is set on it explicitly, and one event is emitted at upgrade. *(Ratified by Islam 2026-10-30.)* (line 273)
ac4: The default changes for programmatic registrations only in a semver-breaking Embedding Interface release, or at a Control API minor version under §7 item 4, each with a release note; every registration response and registration event names the effective Breach Action, so a Host learns of the change before it applies. (line 274)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
