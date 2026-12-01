+++
id = "int-6y867x"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-11: Unified config model with precedence"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-11: Unified config model with precedence/#40b23df6"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac36: FR-11: Unified config model with precedence — The Operator can set configuration at defaults < Agent-kind level < Agent Instance level < invocation override, with deterministic precedence. [ASSUMPTION: precedence chain.]
ac37: FR-11: The same key set at instance level overrides the same key at kind level in the effective config, every time. (line 201)
ac38: FR-11: Config is validated at write time; unknown keys outside the pass-through namespace are rejected with the nearest valid key suggested. (line 202)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 198)
