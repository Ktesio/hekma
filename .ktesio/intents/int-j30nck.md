+++
id = "int-j30nck"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-47: Agents-in-CI recipe"
created = "2026-11-29"
supersedes = ["int-ybqs8x"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Spend is capped per run: the recipe sets the Breach Action to `stop` explicitly (the default is `warn` since 2026-10-30), and a breach executes it within the FR-21 latency bound, and the job ends in a state that names the breach — no path masks a breach as success. (line 510)
ac2: Every lane is wall-clock bounded (`timeout-minutes`); a lane that ends on a bound reports which one — budget or clock — not a generic failure. (line 512)
ac3: Usage lands in `$GITHUB_STEP_SUMMARY` rendered from `--json` output: tokens and derived dollars, labeled estimated (FR-22/FR-23). (line 514)
ac4: Exit codes are the stable documented surface (FR-26): success, breach, and agent failure are distinguishable by a workflow consumer. (line 516)
ac5: The recipe is exercised as a dogfood lane in this repository's own CI — a real Ktesio bot run, budget-capped — not merely documented. (line 518)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
