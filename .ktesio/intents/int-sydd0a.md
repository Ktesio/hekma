+++
id = "int-sydd0a"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-52: Self-announce and leases"
created = "2026-12-02"
supersedes = ["int-z9nz8p"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-52: Self-announce and leases/#e9169074"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac186: FR-52: Self-announce and leases — A framework or client can announce a Run on start, so Hekma knows the Run before its first call and keeps it accurate in hekma ps.
ac187: FR-52: Announcing works through any of three channels, each stating what it returns: an announce header on the Run's first call through the Metering Proxy returns the Run Key and refresh credential in response headers; one call to a Run-scoped announce endpoint of the Control API, authorized by an announce-scoped credential (Caller authority: it can create a Run and set its Caller labels, never raise a ceiling, change a Policy or act on another Run, and it is never the Operator's or Host's bearer), returns the Run Key and refresh credential; an OTel resource attribute creates or updates the Run's identity and Lease but issues no Run Key. (line 593)
ac188: FR-52: A Run that announces itself and routes its model traffic through the Metering Proxy is at depth announced; one that announces without doing so stays at depth observed, keeping its identity and Lease. (line 597)
ac189: FR-52: A Run discovered on the wire or through telemetry and later announced under the same identity stays one Run (FR-49). (line 598)
ac190: FR-52: A Run that announced itself renews its Lease by heartbeat or traffic; an expired Lease shows the Run as silent, and silence alone never stops it. A Run that announces its end, or stays silent past the silent window, is ended. (line 599)
ac191: FR-52: CrewAI and LangGraph helpers are documented as supported only after they are validated against real flows in CI. [ASSUMPTION: the two frameworks named are the first supported pair.] (line 600)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 590)
