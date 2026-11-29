+++
id = "int-08wzwk"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-58: Nodes and hub"
created = "2026-11-29"
supersedes = ["int-12yptj"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Every machine runs a Service Host as a Node; a Hub merges Node summaries into one listing and routes each verb to the Node that owns the Run. (line 652)
ac2: Nodes roll up locally and the Hub never needs per-call records to list Runs. (line 653)
ac3: Each Node authenticates to the Hub separately. An unreachable Node's Runs show as `stale` and keep running; each Node keeps enforcing its own Policies while partitioned; a verb routed to an unreachable Node fails with an error naming that Node and is never reported as applied, and a Selector verb spanning Nodes reports per Node. Each partitioned Node also keeps any holds in place, and the Hub lists a stale Node's Runs with their last-known Run Status, Anomaly flags, and the age of that Node's last summary. (line 654)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
