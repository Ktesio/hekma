+++
id = "int-k4wes9"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-56: Wire hold, release and reroute"
created = "2026-11-29"
supersedes = ["int-rr0q20"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: While a Run is held, every new call it makes waits at the Metering Proxy, up to a per-Run held-call cap beyond which new calls get a typed retryable hold-full response and an Anomaly; calls already forwarded complete, and the hold is qualified accordingly. `hekma ps` shows the Run as `held` with the held-call count and the oldest held call's age. (line 637)
ac2: Release forwards every held call unchanged, in arrival order; reroute forwards them to another configured model; reject returns the typed non-retryable response of the `block` Breach Action (FR-43). (line 638)
ac3: When a held call ends without a release — the client's own timeout, the connection dropping or the process exiting — Hekma records which and shows it on the Run; it never reports the Run as cleanly paused. (line 639)
ac4: Hold, release, reroute and reject accept Selectors (FR-50) and appear in per-call records. (line 640)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
