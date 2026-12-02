+++
id = "int-ez509s"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-47: Agents-in-CI recipe"
created = "2026-12-02"
supersedes = ["int-ddenwb"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-47: Agents-in-CI recipe/#6677f4e7"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac148: FR-47: Agents-in-CI recipe — The docs ship a recipe for running a budget-capped agent as a GitHub Actions step: the recipe starts the agent under Hekma with a Token Budget and Cost Cap, drives a review-style task, writes usage into $GITHUB_STEP_SUMMARY, and the job's outcome is honest about what ended it.
ac149: FR-47: Spend is capped per run: the recipe sets the Breach Action to stop explicitly (the default is warn since 2026-10-30), and a breach executes it within the FR-21 latency bound, and the job ends in a state that names the breach — no path masks a breach as success. (line 510)
ac150: FR-47: Every lane is wall-clock bounded (timeout-minutes); a lane that ends on a bound reports which one — budget or clock — not a generic failure. (line 512)
ac151: FR-47: Usage lands in $GITHUB_STEP_SUMMARY rendered from --json output: tokens and derived dollars, labeled estimated (FR-22/FR-23). (line 514)
ac152: FR-47: Exit codes are the stable documented surface (FR-26): success, breach, and agent failure are distinguishable by a workflow consumer. (line 516)
ac153: FR-47: The recipe is exercised as a dogfood lane in this repository's own CI — a real Ktesio bot run, budget-capped — not merely documented. (line 518)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 505)
