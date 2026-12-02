+++
id = "int-4f76sr"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-7: Pause / resume with honest semantics"
created = "2026-12-02"
supersedes = ["int-radbh5"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-7: Pause / resume with honest semantics/#73425713"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac21: FR-7: Pause / resume with honest semantics — The Operator can pause and resume a running Agent Instance. Pause semantics follow the Adapter's Capability Declaration: guaranteed, best-effort, or unsupported — surfaced before and during use.
ac22: FR-7: Pausing under a best-effort declaration emits a visible qualifier (CLI text and event payload), not a silent success. (line 166)
ac23: FR-7: Pause on an unsupported declaration fails fast with the declaration quoted; it does not attempt a fake pause. (line 167)
ac24: FR-7: Resume restores the pre-pause Lifecycle State trajectory (paused → running) and the Usage Ledger continues from where it left off. (line 168)
ac25: FR-7: Amendment: (Amended 2026-10-30.) For a supervised Run whose traffic passes through the Metering Proxy, the Operator can ask for a wire hold (FR-56) instead of native pause; it is surfaced as a qualified pause, never as native. A pause Breach Action on such a Run whose native pause is unsupported uses the wire hold, qualified. Without a wire path, the rules above stand unchanged. (line 170)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 163)
