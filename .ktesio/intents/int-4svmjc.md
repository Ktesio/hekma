+++
id = "int-4svmjc"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-1: Register an Agent Instance"
created = "2026-11-29"
supersedes = ["int-ehh7vy"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Registering creates an Agent Home containing instance config and an empty Usage Ledger; the Agent Instance enters Lifecycle State `registered`. (line 123)
ac2: Registering two Agent Instances with the same name fails with a clear diagnostic and a remediation hint. (line 124)
ac3: The same Agent kind can be registered as multiple, independently configured Agent Instances. `[ASSUMPTION: multi-instance is in scope v1.]` (line 125)
ac4: Amendment: *(Amended 2026-10-30.)* Runs may also be created by self-announce (FR-52) or wire discovery (FR-51), without registering an Agent Instance. (line 127)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
