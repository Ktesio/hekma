+++
id = "int-h0byfh"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-56: Wire hold, release and reroute"
created = "2026-12-02"
supersedes = ["int-nts5ww"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-56: Wire hold, release and reroute/#632dd0ee"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac211: FR-56: Wire hold, release and reroute — The Operator can hold a Run's calls at the Metering Proxy, pausing the Run with its in-process state intact, and later release, reroute or reject them.
ac212: FR-56: While a Run is held, every new call it makes waits at the Metering Proxy, up to a per-Run held-call cap beyond which new calls get a typed retryable hold-full response and an Anomaly; calls already forwarded complete, and the hold is qualified accordingly. hekma ps shows the Run as held with the held-call count and the oldest held call's age. (line 637)
ac213: FR-56: Release forwards every held call unchanged; held calls leave the queue in arrival order and are forwarded without waiting for each other, so the provider may receive them in a different order; reroute forwards them to another configured model; reject returns the typed non-retryable response of the block Breach Action (FR-43). (line 638)
ac214: FR-56: When a held call ends without a release — the client's own timeout, the connection dropping or the process exiting — Hekma records which and shows it on the Run; it never reports the Run as cleanly paused. (line 639)
ac215: FR-56: Hold, release, reroute and reject accept Selectors (FR-50) and appear in per-call records. (line 640)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 634)
