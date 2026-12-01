+++
id = "int-jbp3zb"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-20: Rate & cost derivation"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-20: Rate & cost derivation/#fd9c4285"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac64: FR-20: Rate & cost derivation — The Operator can supply a Rate (input and output $/1M tokens, per Agent Instance or per model key) and the Engine derives dollar figures in the Usage Ledger from metered tokens.
ac65: FR-20: Changing the Rate re-prices future consumption only; the Usage Ledger keeps historical dollars at the Rate in force when consumed. [ASSUMPTION: no retro-repricing.] (line 265)
ac66: FR-20: With no Rate supplied, dollar features are inert and say so; token features work fully. (line 266)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 262)
