+++
id = "int-vzjvqy"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-43: Governance at the wire and per unit of work"
created = "2026-11-29"
supersedes = ["int-xd8d94"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: A Host can open and close a child Run (FR-49) on a running Agent Instance. Each call is attributed by the run identity it carries (Run Key or identity header), never by time window; a call with no child's identity stays on the parent Run and is never split across open children. A child's usage rolls up to its parent, and the child's budgets and latches apply alongside the parent's and the cumulative ones. *(Amended 2026-10-30: Task became a child Run.)* (line 450)
ac2: A `block` Breach Action refuses further model calls through the Metering Proxy with a typed, non-retryable response until the ceiling is raised or reset. The breach is recorded like any other. (line 455)
ac3: Raising a ceiling re-arms its latch within the same Run. (line 457)
ac4: Per-call records are available to the Host — status class, latency, model when present, tokens, run id, Control Depth, Run Key identity once FR-53 lands, sub-second time — and never contain request or response content. *(Amended 2026-10-30.)* (line 458)
ac5: The docs state that the fence is as cooperative as the meter: an Agent that bypasses the injected endpoint bypasses both (NFR-6). (line 461)
ac6: Amendment: *(Amended 2026-10-30.)* Task is absorbed into Run: a Host unit of work is a child Run (FR-49) the Host opens through the Control API or self-announce. `block` is never a default Breach Action; once configured it always refuses, whatever the Scent-Check Mode. Key custody (FR-53) and bypass detection (FR-54) narrow the cooperative-fence caveat for supervised Runs. (line 464)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
