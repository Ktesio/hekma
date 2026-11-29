+++
id = "int-bwzw9y"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-7: Pause / resume with honest semantics"
created = "2026-11-29"
supersedes = ["int-fp0ech"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Pausing under a `best-effort` declaration emits a visible qualifier (CLI text and event payload), not a silent success. (line 166)
ac2: Pause on an `unsupported` declaration fails fast with the declaration quoted; it does not attempt a fake pause. (line 167)
ac3: Resume restores the pre-pause Lifecycle State trajectory (`paused → running`) and the Usage Ledger continues from where it left off. (line 168)
ac4: Amendment: *(Amended 2026-10-30.)* For a supervised Run whose traffic passes through the Metering Proxy, the Operator can ask for a wire hold (FR-56) instead of native pause; it is surfaced as a qualified pause, never as native. A `pause` Breach Action on such a Run whose native pause is `unsupported` uses the wire hold, qualified. Without a wire path, the rules above stand unchanged. (line 170)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
