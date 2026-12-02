+++
id = "int-p8193c"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-14: Secrets handling"
created = "2026-12-02"
supersedes = ["int-cycd61"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-14: Secrets handling/#f84dcdd1"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac45: FR-14: Secrets handling — Secret-classified config values (API keys, tokens) are stored and delivered to Agents without ever being logged, echoed, or rendered unmasked.
ac46: FR-14: Secrets never appear in Engine/CLI logs, event payloads, or effective-config output (masked rendering only) — enforced by test. (line 219)
ac47: FR-14: Secret values are excluded from any machine-readable output unless an explicit --reveal acknowledgment is used. [ASSUMPTION: reveal flag; storage mechanism (keychain/env/file permissions) is an architecture decision — see addendum.] (line 220)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 216)
