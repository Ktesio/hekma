+++
id = "int-0rfak6"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-43: Governance at the wire and per unit of work"
created = "2026-12-02"
supersedes = ["int-eat06a"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-43: Governance at the wire and per unit of work/#4346fb9b"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac129: FR-43: Governance at the wire and per unit of work — A Host can scope budgets to its own units of work and have a breach refuse further model calls at the Engine's Metering Proxy.
ac130: FR-43: A Host can open and close a child Run (FR-49) on a running Agent Instance. Each call is attributed by the run identity it carries (Run Key or identity header), never by time window; a call with no child's identity stays on the parent Run and is never split across open children. A child's usage rolls up to its parent, and the child's budgets and latches apply alongside the parent's and the cumulative ones. *(Amended 2026-10-30: Task became a child Run.)* (line 450)
ac131: FR-43: A block Breach Action refuses further model calls through the Metering Proxy with a typed, non-retryable response until the ceiling is raised or reset. The breach is recorded like any other. (line 455)
ac132: FR-43: Raising a ceiling re-arms its latch within the same Run. (line 457)
ac133: FR-43: Per-call records are available to the Host — status class, latency, model when present, tokens, run id, Control Depth, Run Key identity once FR-53 lands, sub-second time — and never contain request or response content. *(Amended 2026-10-30.)* (line 458)
ac134: FR-43: The docs state that the fence is as cooperative as the meter: an Agent that bypasses the injected endpoint bypasses both (NFR-6). (line 461)
ac135: FR-43: Amendment: (Amended 2026-10-30.) Task is absorbed into Run: a Host unit of work is a child Run (FR-49) the Host opens through the Control API or self-announce. block is never a default Breach Action; once configured it always refuses, whatever the Scent-Check Mode. Key custody (FR-53) and bypass detection (FR-54) narrow the cooperative-fence caveat for supervised Runs. (line 464)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 446)
