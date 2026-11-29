+++
id = "int-10na2v"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-14: Secrets handling"
created = "2026-11-29"
supersedes = ["int-14nw3m"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Secrets never appear in Engine/CLI logs, event payloads, or effective-config output (masked rendering only) — enforced by test. (line 219)
ac2: Secret values are excluded from any machine-readable output unless an explicit `--reveal` acknowledgment is used. `[ASSUMPTION: reveal flag; storage mechanism (keychain/env/file permissions) is an architecture decision — see addendum.]` (line 220)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
