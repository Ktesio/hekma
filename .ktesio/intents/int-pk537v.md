+++
id = "int-pk537v"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-12: Adapter config mapping"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-12: Adapter config mapping/#310759cb"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac39: FR-12: Adapter config mapping — Each Adapter maps unified config keys to the Agent's native mechanism (files, env vars, flags) at start time; agent-native extras live under an explicit pass-through namespace.
ac40: FR-12: A documented unified key (e.g. model selection) lands in the Agent's native config for both the reference Adapter and a mock second Adapter in tests. (line 207)
ac41: FR-12: Pass-through keys are delivered verbatim and marked as un-validated in effective-config output. (line 208)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 204)
