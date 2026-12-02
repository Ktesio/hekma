+++
id = "int-mqywwe"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-27: Published Adapter Contract with Capability Declaration"
created = "2026-12-02"
supersedes = ["int-a7grqh"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-27: Published Adapter Contract with Capability Declara...#d9c8f6db"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac83: FR-27: Published Adapter Contract with Capability Declaration — The Adapter Contract is a versioned, documented specification; every Adapter carries a machine-readable Capability Declaration consumed by the Engine and surfaced to the Operator.
ac84: FR-27: The Engine refuses to load an Adapter whose declaration omits a mandatory section, with a diagnostic naming it. (line 313)
ac85: FR-27: A contract conformance test-kit runs against any Adapter and reports per-capability compliance. [ASSUMPTION: conformance kit in v1 — it is how "identical controls" stays testable.] (line 314)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 310)
