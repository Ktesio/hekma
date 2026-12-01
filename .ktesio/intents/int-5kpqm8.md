+++
id = "int-5kpqm8"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-18: Token Budgets"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-18: Token Budgets/#0259acbf"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac56: FR-18: Token Budgets — The Operator can set a Token Budget per Agent Instance at two scopes: per-run and cumulative. [ASSUMPTION: scopes; per-window (daily/monthly) deferred.]
ac57: FR-18: Consumption reaching the budget triggers the configured Breach Action within one metering interval. (line 250)
ac58: FR-18: Budgets are inspectable and changeable while running; changes apply immediately. (line 251)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 247)
