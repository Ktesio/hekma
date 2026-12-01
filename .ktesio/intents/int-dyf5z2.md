+++
id = "int-dyf5z2"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-1: Register an Agent Instance"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-1: Register an Agent Instance/#5f5531b7"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac1: FR-1: Register an Agent Instance — The Operator can register an Agent Instance from an installed Adapter, giving it a unique name in the Fleet.
ac2: FR-1: Registering creates an Agent Home containing instance config and an empty Usage Ledger; the Agent Instance enters Lifecycle State registered. (line 123)
ac3: FR-1: Registering two Agent Instances with the same name fails with a clear diagnostic and a remediation hint. (line 124)
ac4: FR-1: The same Agent kind can be registered as multiple, independently configured Agent Instances. [ASSUMPTION: multi-instance is in scope v1.] (line 125)
ac5: FR-1: Amendment: (Amended 2026-10-30.) Runs may also be created by self-announce (FR-52) or wire discovery (FR-51), without registering an Agent Instance. (line 127)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 120)
